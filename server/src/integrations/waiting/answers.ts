import { randomUUID } from 'node:crypto';
import path from 'node:path';
import { answeredBy } from '../../../../shared/chat/answeredBy.js';
import { readJsonSync, writeJsonSync } from '../../../../shared/node/json.js';
import { errText } from '../../../../shared/util.js';
import { STATE_DIR } from '../../config.js';
import { log } from '../../log.js';
import { actFor, commandFor, type Button } from './asks.js';
import type { WaitingRow } from './rows.js';
import { Away, type Target } from './targets.js';

const NOTE_MS = 60_000;
const RETRY_MS = 60_000;

// An answer until the Mac that asked has it. tried: when a press on Retry did not reach it either.
export type Kept = {
  key: string;
  row: WaitingRow;
  button: string;
  said: string;
  at: number;
  tried?: number;
  onCard?: true;
};
// What has the first place for a minute after a press, about that chat.
export type Note = { row: WaitingRow; text: string; detail?: string; buttons: Button[]; until: number };

type Deps = {
  target: (from?: string) => Target;
  // Something shows differently now.
  changed: () => void;
  file?: string;
};

const AFTER_DENY: Button[] = [
  { id: 'words', label: 'Reply', reply: true },
  { id: 'stop', label: 'Nothing, just stop' },
];

const isKept = (v: unknown): v is Kept => {
  const k = v as Partial<Kept> | null;
  return typeof k?.key === 'string' && typeof k.button === 'string' && typeof k.row?.chat === 'string';
};

// What your answers sent, each to the Mac that asked. One for a Mac that is away is kept until that Mac is back.
export class Answers {
  private kept: Kept[];
  private note: Note | undefined;
  private file: string;
  // One at a time for each Mac, so none is sent twice.
  private lines = new Map<string, Promise<unknown>>();
  // On its way for the first time: not said to be kept yet.
  private going = new Set<string>();
  private tries = new Map<string, number>();
  private popped = false;

  constructor(private d: Deps) {
    this.file = d.file ?? path.join(STATE_DIR, 'kept-answers.json');
    const saved = readJsonSync<unknown>(this.file, []);
    this.kept = Array.isArray(saved) ? saved.filter(isKept) : [];
  }

  waiting = () => this.kept.filter((k) => !this.going.has(k.key));

  noteNow(now = Date.now()) {
    if (this.note && this.note.until <= now) this.note = undefined;
    return this.note;
  }

  // The answer to this request is given, so it shows no more.
  has = (r: WaitingRow) => this.kept.some((k) => k.row.id === r.id) || this.note?.row.id === r.id;

  // What comes up after a press is shown at once, without a sound.
  takePop() {
    const was = this.popped;
    this.popped = false;
    return was;
  }

  // onCard: it was pressed in an app, which asks nothing more after Deny.
  async press(row: WaitingRow, button: string, typed = '', onCard = false) {
    const pick = /^pick:(\d+)$/.exec(button);
    const said = pick ? (row.picks?.[Number(pick[1])] ?? '') : typed.trim();
    const k: Kept = { key: randomUUID(), row, button, said, at: Date.now(), ...(onCard && { onCard: true as const }) };
    this.note = undefined;
    this.going.add(k.key);
    this.save([...this.kept, k]);
    await this.deliver(k.key, true);
    this.going.delete(k.key);
    this.pop();
  }

  async retry(key: string) {
    if (!(await this.deliver(key))) this.save(this.kept.map((k) => (k.key === key ? { ...k, tried: Date.now() } : k)));
    this.pop();
  }

  // The request is back with its buttons.
  takeBack(key: string) {
    this.drop(key);
    this.pop();
  }

  // Of a Mac that is back, or answers at least: all at once now, else once a minute.
  async sendAll(from: string, now = false) {
    const own = this.waiting().filter((k) => (k.row.from ?? '') === from);
    if (!own.length || (!now && Date.now() - (this.tries.get(from) ?? 0) < RETRY_MS)) return;
    this.tries.set(from, Date.now());
    for (const k of own) if (!(await this.deliver(k.key))) break;
    this.d.changed();
  }

  private pop() {
    this.popped = true;
    this.d.changed();
  }

  private save(next: Kept[]) {
    this.kept = next;
    try {
      writeJsonSync(this.file, next);
    } catch (err) {
      log('waiting', 'could not save the kept answers', err);
    }
  }

  private drop(key: string) {
    if (this.kept.some((k) => k.key === key)) this.save(this.kept.filter((k) => k.key !== key));
  }

  // False while that Mac is away.
  private deliver(key: string, first = false): Promise<boolean> {
    const from = this.kept.find((k) => k.key === key)?.row.from ?? '';
    const run = (this.lines.get(from) ?? Promise.resolve()).then(() => this.sendNow(key, first));
    this.lines.set(from, run);
    return run;
  }

  private async sendNow(key: string, first: boolean): Promise<boolean> {
    const k = this.kept.find((x) => x.key === key);
    // Taken back or sent meanwhile.
    if (!k) return true;
    try {
      const gone = !(await this.send(k));
      if (gone) await this.late(k, first);
      // Stopping or writing to the chat would not reach the agent of a build's task.
      else if (first && k.button === 'deny' && !k.row.ofTask && !k.onCard)
        this.say(k.row, 'Denied. What should it do instead?', '', AFTER_DENY);
    } catch (err) {
      if (err instanceof Away) return false;
      const again = k.button === 'words' || k.button === 'stop' ? AFTER_DENY : k.row.buttons;
      this.say(k.row, 'Not sent', errText(err), again);
    }
    this.drop(key);
    return true;
  }

  private say(row: WaitingRow, text: string, detail: string, buttons: Button[] = []) {
    this.note = { row, text, ...(detail && { detail }), buttons, until: Date.now() + NOTE_MS };
  }

  // False when the request is no longer open.
  private async send({ key, row, button, said }: Kept): Promise<boolean> {
    const to = this.d.target(row.from);
    if (button === 'stop') return to.send(row.chat, { type: 'interrupt' }).then(() => true);
    // The same id when it is sent again, so the chat takes it once.
    if (button === 'words') return to.send(row.chat, { type: 'prompt', text: said, id: key }).then(() => true);
    if (row.build) {
      const view = await to.build(row.chat, row.build.run);
      const act = actFor(view?.questions ?? [], row, button, said);
      if (act) await to.act(row.chat, row.build.run, act);
      return Boolean(act);
    }
    const open = (await to.pending(row.chat)).find((r) => r.id === row.id);
    if (!open) return false;
    const msg = commandFor(open, button, said);
    if (!msg) throw new Error('Open the chat to answer');
    await to.send(row.chat, msg);
    return true;
  }

  private async late(k: Kept, first: boolean) {
    const answered = await this.d
      .target(k.row.from)
      .answered(k.row.id)
      .catch(() => null);
    const how = { allow: 'allowed', deny: 'denied' }[k.button] ?? 'answered';
    // It arrived the first time, only its reply was lost.
    if (!first && answered?.on === 'Mac' && answered.how === how) return;
    this.say(k.row, 'Already answered', answeredBy(answered));
  }
}
