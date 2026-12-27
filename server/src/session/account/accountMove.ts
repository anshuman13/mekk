import { randomUUID } from 'node:crypto';
import type { Account, OnAccount } from '../../../../shared/protocol.js';
import { errText } from '../../../../shared/util.js';
import { providerLabel } from '../../../../shared/workspace/providers.js';
import type { AccountUse } from '../../agent/types.js';
import type { AgentSession } from '../session.js';
import { asEvent, changeLine, dropLine, linesOf, saveLines } from './accountLines.js';
import type { UserEvent } from '../messageQueue.js';
import type { Wait } from './accountWait.js';

type Lines = ReturnType<typeof linesOf>;

// Which account the chat uses, how it moves to another one, and what both apps show of it (`onAccount`).
export class AccountMove {
  private failed: string | undefined;
  // What the last move changed, for when the agent can't start there.
  private before: { waited: Wait | null; free?: boolean; note?: string; at: number; line?: string } | undefined;
  // Lines of a chat that has no session yet.
  private unsaved: Lines = [];
  // The last move was made while the own account had room.
  private free: boolean | undefined;
  // What stands under the first answer of a question to Mordin that started on the other account.
  private note: string | undefined;

  // You closed the line over the box since the last move.
  private hidden = false;

  constructor(private s: AgentSession) {}

  private use(): AccountUse {
    const { driver } = this.s;
    const only = { id: driver.account, name: providerLabel(driver.provider) };
    return driver.onAccount?.() ?? { own: only, used: only, room: true };
  }

  now(): OnAccount {
    const { room, bothFull, ...use } = this.use();
    const wait = this.s.wait.now;
    const away = use.own.id !== use.used.id;
    return {
      ...use,
      ...(wait && { waits: { why: wait.why, ...(wait.until && { until: wait.until }) } }),
      ...(bothFull && this.asks && { bothFull }),
      ...(away && room && !this.wasFree && { back: true as const }),
      ...(away && this.failed && { failed: this.failed }),
      ...(away && this.told && { told: true as const }),
    };
  }

  // The accounts of a question to Mordin that has not started, which goes to the first one with room. Once you chose an
  // account, or the other one did not start, it waits like any chat.
  get asks() {
    const { driver, state } = this.s;
    const started = state.session.sessionId || state.events.some((e) => e.kind === 'user' && !e.queued);
    return this.before || started ? null : (driver.askAccounts ?? null);
  }

  private get told() {
    return Boolean(this.note || this.hidden || this.last?.told);
  }

  // The line of the last move, or of Mordin's answer.
  private get last() {
    const lines = [...linesOf(this.s.state.session.sessionId), ...this.unsaved];
    return lines.filter((l) => l.told || l.free !== undefined).at(-1);
  }

  // It comes back when the own account does, unless it said that already.
  hide() {
    const { last } = this;
    if (this.now().back) this.free = true;
    this.hidden = true;
    if (last) {
      const line = { ...last, told: true as const, free: this.wasFree };
      const { sessionId } = this.s.state.session;
      this.unsaved = this.unsaved.map((l) => (l.id === line.id ? line : l));
      if (sessionId) changeLine(sessionId, line);
    }
    this.tell();
  }

  startedWith(note: string) {
    this.note = note;
    this.tell();
  }

  // The chat has its first answer.
  answered() {
    const { note } = this;
    if (!note) return;
    this.note = undefined;
    this.line(note, { told: true });
  }

  private get wasFree() {
    this.free ??= Boolean(
      linesOf(this.s.state.session.sessionId)
        .filter((l) => l.free !== undefined)
        .at(-1)?.free,
    );
    return this.free;
  }

  // Whether what it shows can change by itself.
  get changes() {
    const { own, used } = this.s.state.session.onAccount ?? {};
    return Boolean(this.s.wait.now) || own?.id !== used?.id;
  }

  tell() {
    if (this.s.closed) return;
    const onAccount = this.now();
    if (JSON.stringify(onAccount) !== JSON.stringify(this.s.state.session.onAccount)) this.s.setSession({ onAccount });
  }

  private line(text: string, more: Pick<Lines[number], 'free' | 'told'> = {}) {
    const line = { id: `account:${randomUUID()}`, text, at: Date.now(), ...more };
    this.s.pushEvent(asEvent(line));
    const { sessionId } = this.s.state.session;
    if (sessionId) saveLines(sessionId, [line]);
    else this.unsaved.push(line);
    return line.id;
  }

  wentOn(text: string) {
    this.line(text);
  }

  // The chat has its first session.
  bind(sessionId: string) {
    if (this.unsaved.length) saveLines(sessionId, this.unsaved.splice(0));
  }

  // The lines in a loaded history, up to where the chat went back to.
  load() {
    const { from } = this.s.back;
    this.s.log.weave(
      linesOf(this.s.state.session.sessionId)
        .filter((l) => l.at < from)
        .map(asEvent),
    );
  }

  to(a: Account) {
    if (this.change(a)) this.s.wait.moved();
    this.tell();
  }

  // note: a question to Mordin goes there by itself, and this is the line under its answer. False when it can't.
  change(a: Account, note?: string) {
    const { driver, wait } = this.s;
    const { own, room } = this.use();
    this.before = { waited: wait.now, free: this.free, note: this.note, at: Date.now() };
    try {
      driver.setAccount(a);
    } catch (err) {
      this.stays(own.id === a, errText(err));
      return false;
    }
    this.failed = undefined;
    this.hidden = false;
    this.note = note;
    this.free = a !== own.id && room;
    this.s.setSession({ account: a, accounts: driver.accounts() });
    if (!note) this.before.line = this.line(`From here on ${this.use().used.name}`, { free: this.free });
    return true;
  }

  // The agent ended before it answered on the account the chat was moved to, so nothing sent since then reached it.
  notMoved(why: string) {
    const { driver, state, wait, waiting } = this.s;
    const own = this.use().own.id === state.session.account;
    this.s.setSession({ account: driver.account, accounts: driver.accounts() });
    const { before } = this;
    if (before) {
      this.free = before.free;
      this.note = before.note;
      if (before.line) this.drop(before.line);
      waiting.giveBack(state.events.filter((e): e is UserEvent => e.kind === 'user' && !e.queued && e.at >= before.at));
      if (before.waited) wait.start({ ...before.waited, ...driver.blocked?.() });
    }
    this.stays(own, why);
  }

  private drop(id: string) {
    const { sessionId } = this.s.state.session;
    this.s.log.remove((e) => e.id === id);
    this.unsaved = this.unsaved.filter((l) => l.id !== id);
    if (sessionId) dropLine(sessionId, id);
  }

  private stays(own: boolean, why: string) {
    if (own) this.failed = why;
    this.s.system(`Still on ${this.use().used.name}: ${why}`, true);
    this.tell();
  }
}
