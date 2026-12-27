import { clock, errText } from '../../../../shared/util.js';
import { endsByItself } from '../../../../shared/build/build.js';
import type { Blocked } from '../../agent/types.js';
import { log } from '../../log.js';
import type { AgentSession } from '../session.js';
import { after } from '../wakeups.js';

// The provider's own clock can lag the reset time it reports.
export const RESET_MARGIN = 60_000;
const LOOK_MS = 60_000;

// What the agent reads when a turn the limit cut goes on. The chat shows only your words.
export const GO_ON = 'The usage limit has reset. Continue where you stopped.';
export const GO_ON_MOVED = 'This chat goes on with another account. Continue where you stopped.';

// cut: a turn was cut, so the chat goes on also without a message of yours.
export type Wait = Blocked & { cut: boolean };

// The reset itself, when the chat went on just after it.
const wentOnAt = (until: number | null, now = Date.now()) => (until && now - until < 2 * RESET_MARGIN ? until : now);

// A chat whose account is full or signed out waits for it here, and goes on by itself. Only you move it to another
// account (accountMove.ts).
export class AccountWait {
  now: Wait | null = null;
  private timer: NodeJS.Timeout | null = null;

  constructor(private s: AgentSession) {}

  // Why a message can't go now. A task of a build waits with its build.
  blocked(): Blocked | null {
    if (this.s.task) return null;
    return this.now ?? this.blockedNow();
  }

  private blockedNow(): Blocked | null {
    const { driver, move } = this.s;
    const own = driver.blocked?.() ?? null;
    return own && (move.asks?.blocked() ?? own);
  }

  // Signed out, so its agent can't start.
  get signedOut() {
    return this.blocked()?.why === 'signed_out';
  }

  start(wait: Wait) {
    if (this.s.task) return;
    this.set({ ...wait, cut: wait.cut || Boolean(this.now?.cut) });
    this.s.waiting.hold();
  }

  // Lets a message wait instead of trying it, which would show a failed turn. False when it can go.
  holds(text: string, id: string, voice = false) {
    const blocked = this.blocked();
    const { archived, state, waiting } = this.s;
    if (!blocked || archived || state.session.readOnly || state.session.running) return false;
    waiting.queue(text, id, voice);
    this.start({ ...blocked, cut: false });
    return true;
  }

  // The same for what is in the queue already.
  holdsQueue() {
    const blocked = this.blocked();
    if (blocked) this.start({ ...blocked, cut: false });
    return Boolean(blocked);
  }

  // A turn starts all the same: a build that goes on at the reset, or Send now. Nothing has to be taken up again.
  turnStarts() {
    const { now } = this;
    if (!now) return;
    if (now.until && now.until <= Date.now()) {
      this.set(null);
      this.s.waiting.letGo();
    } else if (now.cut) this.set({ ...now, cut: false });
  }

  // You pressed Stop: what waits is held for you.
  stop() {
    if (!this.now) return;
    this.set(null);
    this.s.waiting.hold();
  }

  close() {
    if (this.timer) clearTimeout(this.timer);
    this.timer = null;
  }

  private set(wait: Wait | null) {
    this.close();
    this.now = wait;
    if (wait) this.arm(wait);
    this.s.move.tell();
  }

  private arm({ until }: Wait) {
    const reset = until ? until + RESET_MARGIN : Number.POSITIVE_INFINITY;
    const now = Date.now();
    this.timer = after(reset > now ? Math.min(reset, now + LOOK_MS) : now + LOOK_MS, () => {
      this.look().catch((err) => {
        log('chat', `could not check the account of ${this.s.id}`, errText(err));
        if (this.now) this.set(this.now);
      });
    });
    this.timer.unref?.();
  }

  // Whether the account has room now, by its sign-in, its mark and then its live usage.
  async look() {
    const wait = this.now;
    if (!wait || this.s.closed) return;
    if (this.s.state.session.running) return this.arm(wait);
    const still = await this.still(wait);
    if (this.now !== wait || this.s.closed) return;
    if (this.s.state.session.running) return this.arm(wait);
    if (still) return this.start({ ...still, cut: wait.cut });
    this.goOn();
  }

  // You moved the chat to another account: it goes on there at once, or waits for that one.
  moved() {
    const blocked = this.blockedNow();
    if (blocked) this.start({ ...blocked, cut: false });
    else this.goOn(GO_ON_MOVED);
  }

  private async still(wait: Wait): Promise<Blocked | null> {
    const { driver, move } = this.s;
    const left = (wait.until ?? 0) + RESET_MARGIN - Date.now();
    if (left > 0 && left <= RESET_MARGIN) return wait;
    const { asks } = move;
    if (asks) {
      const seat = await asks.withRoom();
      if (this.now !== wait || this.s.closed || this.s.state.session.running) return wait;
      if (!seat) return this.blockedNow() ?? wait;
      return seat.account === driver.account || move.change(seat.account, seat.note) ? null : this.blockedNow();
    }
    // Codex and OpenRouter have no usage to read first, so they go on at the time.
    if (driver.stillBlocked) return driver.stillBlocked();
    return left > 0 ? wait : null;
  }

  // moved: what the agent reads when it goes on elsewhere, which has its own line in the chat.
  private goOn(moved?: string) {
    const { now, s } = this;
    if (!now) return;
    this.set(null);
    s.waiting.letGo();
    const build = s.runs.buildFor(s.id);
    // A build that waits for a time of its own starts its own turn, and the messages go after it.
    if (build?.state === 'running' || endsByItself(build?.why ?? '')) return;
    // You paused the build meanwhile.
    if (build && now.cut) return s.waiting.hold();
    if (!now.cut && !s.waiting.queued.length) return;
    if (!moved) s.move.wentOn(`Went on at ${clock(wentOnAt(now.until))}`);
    if (now.cut) s.waiting.takeUp(moved ?? GO_ON);
    else s.waiting.dequeue();
  }
}
