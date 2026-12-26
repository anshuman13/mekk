import type { BuildQuestion, BuildView, ChatRun, LiveChat } from '../../../../shared/protocol.js';
import type { BannerLine } from '../../../../shared/node/banner.js';
import { errText } from '../../../../shared/util.js';
import type { Host } from '../../host/client.js';
import { log } from '../../log.js';
import { Places } from './places.js';
import { Rang } from './rang.js';
import { rowOf, waitsOf, type WaitingRow, type Waits } from './rows.js';

const SOON_MS = 200;
// A stop time that has passed changes no message of the host.
const EVERY_MS = 5000;
// By then a run has its reason, and one that went on by itself no longer waits.
const SETTLE_MS = 2000;

type Deps = {
  live: { chats: Map<string, LiveChat>; runs: ChatRun[] };
  onScreen: () => Set<string>;
  host: Pick<Host, 'req'>;
  muted: (sessionId: string) => Promise<boolean>;
  mac: () => string;
  app: string;
  banner: (line: BannerLine) => boolean;
  rang?: Rang;
};

// The chats of this Mac that wait for you, kept up to date, and the notifications about them.
export class Waiting {
  private rang: Rang;
  private places: Places;
  private clock: NodeJS.Timeout | undefined;
  private timer: NodeJS.Timeout | undefined;
  private busy: Promise<void> | undefined;
  private again = false;
  private seen = new Map<string, number>();
  private questions = new Map<string, BuildQuestion | undefined>();

  constructor(private d: Deps) {
    this.rang = d.rang ?? new Rang();
    this.places = new Places(d.banner, d.app);
  }

  // Before the first list of the host nothing is known. A host that restarts starts it again.
  start() {
    this.clock ??= setInterval(() => {
      this.places.flush();
      this.changed();
    }, EVERY_MS).unref();
    this.changed();
  }

  changed = () => {
    if (!this.clock) return;
    this.timer ??= setTimeout(() => {
      this.timer = undefined;
      void this.update();
    }, SOON_MS);
  };

  // One at a time, and once more when something changed meanwhile.
  update(): Promise<void> {
    if (this.busy) {
      this.again = true;
      return this.busy;
    }
    this.busy = this.look()
      .catch((err) => log('waiting', 'could not read what waits', err))
      .then(() => {
        this.busy = undefined;
        if (!this.again) return;
        this.again = false;
        return this.update();
      });
    return this.busy;
  }

  private async look() {
    const waits = this.settled(waitsOf(this.d.live.chats, this.d.live.runs));
    const away: Waits[] = [];
    const silent: Waits[] = [];
    const seen = this.d.onScreen();
    for (const w of waits) {
      const muted = w.sessionId ? await this.d.muted(w.sessionId).catch(() => false) : false;
      (muted || seen.has(w.chat) ? silent : away).push(w);
    }
    // One you looked at comes back without a sound.
    this.rang.note(silent);
    const rows = await Promise.all(away.map((w) => this.row(w)));
    this.show(rows);
  }

  private show(rows: WaitingRow[]) {
    this.places.show(rows, this.rang.rings);
    this.rang.note(rows);
  }

  private settled(waits: Waits[], now = Date.now()) {
    const ids = new Set(waits.flatMap((w) => w.asks));
    for (const id of this.seen.keys()) if (!ids.has(id)) this.seen.delete(id);
    return waits.filter((w) => {
      if (!w.run || w.run.engine || w.asks.length > 1) return true;
      const at = this.seen.get(w.asks[0]) ?? now;
      this.seen.set(w.asks[0], at);
      if (now - at >= SETTLE_MS) return true;
      setTimeout(this.changed, SETTLE_MS - (now - at)).unref();
      return false;
    });
  }

  private async row(w: Waits): Promise<WaitingRow> {
    return rowOf(w, this.d.mac(), w.run?.engine && !w.request ? await this.question(w, w.run) : undefined);
  }

  // The live list only says that a build asks something. Read once for each question.
  private async question(w: Waits, run: ChatRun) {
    const key = JSON.stringify([run.id, run.rounds.filter((r) => r.outcome === 'question')]);
    if (this.questions.has(key)) return this.questions.get(key);
    try {
      const view = await this.d.host.req<BuildView | null>({ op: 'build', id: w.chat, run: run.id, ask: 'view' });
      const asks = view?.questions.find((q) => q.kind !== 'request');
      if (this.questions.size > 50) this.questions.clear();
      this.questions.set(key, asks);
      return asks;
    } catch (err) {
      const why = errText(err);
      log('waiting', `could not read what build ${run.id} asks: ${why}`);
      // The chat of the build is closed. A host that is away is asked again.
      if (!why.startsWith('The agent host')) this.questions.set(key, undefined);
      return undefined;
    }
  }
}
