import { randomUUID } from 'node:crypto';
import type { Account, OnAccount } from '../../../../shared/protocol.js';
import { errText } from '../../../../shared/util.js';
import { providerLabel } from '../../../../shared/workspace/providers.js';
import type { AccountUse } from '../../agent/types.js';
import type { AgentSession } from '../session.js';
import { asEvent, linesOf, saveLines } from './accountLines.js';
import type { Wait } from './accountWait.js';

type Lines = ReturnType<typeof linesOf>;

// Which account the chat uses, how it moves to another one, and what both apps show of it (`onAccount`).
export class AccountMove {
  private failed: string | undefined;
  // What it waited for before the last move, for when the agent can't start there.
  private waited: Wait | null = null;
  // Lines of a chat that has no session yet.
  private unsaved: Lines = [];
  // The last move was made while the own account had room.
  private free: boolean | undefined;
  // What stands under the first answer of a question to Mordin that started on the other account.
  private note: string | undefined;

  constructor(private s: AgentSession) {}

  private use(): AccountUse {
    const { driver } = this.s;
    const only = { id: driver.account, name: providerLabel(driver.provider) };
    return driver.onAccount?.() ?? { own: only, used: only, room: true };
  }

  now(): OnAccount {
    const { room, ...use } = this.use();
    const wait = this.s.wait.now;
    const away = use.own.id !== use.used.id;
    return {
      ...use,
      ...(wait && { waits: { why: wait.why, ...(wait.until && { until: wait.until }) } }),
      ...(away && room && !this.wasFree && { back: true as const }),
      ...(away && this.failed && { failed: this.failed }),
      ...(away && this.told && { told: true as const }),
    };
  }

  private get told() {
    if (this.note) return true;
    const lines = [...linesOf(this.s.state.session.sessionId), ...this.unsaved];
    return Boolean(lines.filter((l) => l.told || l.free !== undefined).at(-1)?.told);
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
    const { driver, wait } = this.s;
    const { own, room } = this.use();
    const waited = wait.now;
    try {
      driver.setAccount(a);
    } catch (err) {
      return this.stays(own.id === a, errText(err));
    }
    this.failed = undefined;
    this.note = undefined;
    this.waited = waited;
    this.free = a !== own.id && room;
    this.s.setSession({ account: a, accounts: driver.accounts() });
    this.line(`From here on ${this.use().used.name}`, { free: this.free });
    wait.moved();
    this.tell();
  }

  // The agent ended before it answered on the account the chat was moved to.
  notMoved(why: string) {
    const { driver, state, wait } = this.s;
    const own = this.use().own.id === state.session.account;
    this.s.setSession({ account: driver.account, accounts: driver.accounts() });
    if (this.waited && wait.blocked()) wait.start(this.waited);
    this.stays(own, why);
  }

  private stays(own: boolean, why: string) {
    if (own) this.failed = why;
    this.s.system(`Still on ${this.use().used.name}: ${why}`, true);
    this.tell();
  }
}
