// A chat whose account is full, signed out or not its own, for POST /stub/account. The words are those of the sketches
// "When an account is full" and "A new chat when the account is full". It does what the server does on Go on, Go back
// and Take it back (server/src/session/account).
import { answeredWith } from '../../shared/account';
import type {
  ChatEvent,
  ClientMessage,
  LiveChat,
  NewChatInfo,
  OnAccount,
  ServerState,
  SessionInfo,
} from '../../shared/protocol';
import { putRows, setFull } from './hub';
import { row } from './hubRows';

const WORK = { id: 'alt', name: 'Work' } as const;
const PERSONAL = { id: 'main', name: 'Personal' } as const;
const CODEX = { id: 'main', name: 'Codex' } as const;

export const ACCOUNT_CHAT = 'a-prices';
const TITLE = 'Winter prices';
const BIKES = 'Leave the children’s bikes as they are.';
const QUESTION = 'What did we decide on the loan bikes?';
const ANSWER = 'You keep six loan bikes, and Lin orders the chains on Friday.';
const LAST = 'Make a list of the bikes that need new chains.';

// The next time the clock shows it, or that weekday (0 is Sunday).
function next(hour: number, minute: number, weekday?: number) {
  const at = new Date();
  at.setHours(hour, minute, 0, 0);
  while (at.getTime() <= Date.now() || (weekday !== undefined && at.getDay() !== weekday)) at.setDate(at.getDate() + 1);
  return at.getTime();
}
const until = (n: number) => ({ why: 'full' as const, until: n });

type State = {
  on: OnAccount;
  waits?: true;
  said?: 'moved' | 'back' | 'stayed';
  asks?: 'answered' | 'waits';
  out?: true;
};
const home = { own: WORK, used: WORK, other: PERSONAL };
const away = { own: WORK, used: PERSONAL };
const STATES: Record<string, () => State> = {
  full: () => ({ on: { ...home, waits: until(next(12, 10)) }, waits: true }),
  back: () => ({ on: home, said: 'back' }),
  still: () => ({ on: { ...home, waits: until(next(17, 10)) }, waits: true }),
  // Go on with Personal failed.
  stayed: () => ({ on: { ...home, waits: until(next(12, 10)) }, waits: true, said: 'stayed' }),
  week: () => ({ on: { ...home, waits: until(next(9, 0, 1)) } }),
  both: () => ({ on: { own: WORK, used: WORK, waits: until(next(12, 10)) } }),
  out: () => ({ on: { ...home, waits: { why: 'signed_out' } }, waits: true }),
  personal: () => ({ on: away, said: 'moved' }),
  room: () => ({ on: { ...away, back: true }, said: 'moved' }),
  failed: () => ({ on: { ...away, back: true, failed: 'The Claude CLI ended' }, said: 'moved' }),
  // A question to Mordin: Personal answered it, or both are full.
  mordin: () => ({ on: { ...away, told: true }, asks: 'answered' }),
  mordinout: () => ({ on: { ...away, told: true }, asks: 'answered', out: true }),
  mordinboth: () => ({ on: { own: WORK, used: WORK, bothFull: true, waits: until(next(12, 10)) }, asks: 'waits' }),
  codex: () => ({ on: { own: CODEX, used: CODEX, waits: until(next(12, 10)) }, waits: true }),
};
const noteOf = ({ out }: State) => answeredWith('work', out ? { why: 'signed_out', until: null } : until(next(12, 10)));

// The same question on the phone's Mordin page, and Home with both accounts full.
function putMordin(state: State | null) {
  const now = Date.now();
  const asks = state?.asks;
  const at = next(12, 10);
  const said = asks === 'waits' ? { state: 'asked', until: at } : { state: 'done', answer: ANSWER };
  const note = state && asks === 'answered' ? { note: noteOf(state) } : {};
  const asked = row('thread', 'q-bikes', now, { kind: 'question', text: QUESTION, at: now, ...said, ...note });
  putRows([{ ...asked, deleted: !asks }]);
  const waits = [
    { what: 'New messages in Slack', since: now - 20 * 60_000 },
    { what: 'Summary of Stock and suppliers', since: now - 5 * 60_000 },
  ];
  setFull(asks === 'waits' ? { until: at, accounts: 2, waits } : null);
}
export const ACCOUNT_STATES = Object.keys(STATES);

type Wire = { changed: (id: string) => void };

export class AccountChats {
  private state: State | null = null;
  private events: ChatEvent[] = [];
  // The chat New chat made while the account was full, with what it was sent.
  private fresh: { id: string; events: ChatEvent[]; on: OnAccount } | null = null;
  private made = 0;

  constructor(
    private base: ServerState,
    private wire: Wire,
  ) {}

  set(name: string) {
    if (name === 'none') this.state = null;
    else if (STATES[name]) this.state = STATES[name]();
    else return false;
    putMordin(this.state);
    this.fresh = null;
    this.events = this.state ? this.story(this.state) : [];
    this.wire.changed(ACCOUNT_CHAT);
    return true;
  }

  has = (id: string | null) => Boolean(id && (this.fresh?.id === id || (this.state && id === ACCOUNT_CHAT)));

  private event(kind: 'user' | 'assistant' | 'system', text: string, more: object = {}): ChatEvent {
    const n = ++this.made;
    const id = kind === 'system' ? `account:${n}` : `acc-${n}`;
    return { id, kind, text, at: n - 60_000, ...more } as ChatEvent;
  }
  private queued = (text: string, id?: string) =>
    this.event('user', text, { queued: true, removable: true, ...(id && { id }) });

  private story(state: State) {
    const { waits, said, asks } = state;
    if (asks === 'waits') return [this.queued(QUESTION)];
    if (asks)
      return [
        this.event('user', QUESTION),
        this.event('assistant', ANSWER, { streaming: false }),
        this.event('system', noteOf(state)),
      ];
    const start = [
      this.event('user', 'Raise the winter prices by 4 percent and round them to the nearest 5.'),
      this.event('assistant', 'I changed the price list. Now I check the 212 prices one by one.', { streaming: false }),
    ];
    if (said === 'stayed') {
      const why = 'Still on Work: the Claude CLI ended';
      return [...start, this.queued(BIKES), { ...this.event('system', why, { error: true }), id: 'stayed' }];
    }
    if (said)
      return [
        ...start,
        this.event('system', said === 'moved' ? 'From here on Personal' : 'Went on at 12:10'),
        this.event('user', BIKES),
        this.event('assistant', 'All 212 prices are raised and rounded.', { streaming: false }),
      ];
    return waits ? [...start, this.queued(BIKES)] : start;
  }

  private at(id: string | null) {
    if (this.fresh && this.fresh.id === id) return this.fresh;
    return this.state && id === ACCOUNT_CHAT ? { id, events: this.events, on: this.state.on } : undefined;
  }

  stateOf(id: string | null): ServerState | undefined {
    const chat = this.at(id);
    if (!chat) return undefined;
    const { on, events } = chat;
    const held = on.waits && events.some((e) => e.kind === 'user' && e.queued);
    const session: SessionInfo = {
      ...this.base.session,
      id: chat.id,
      sessionId: `s-${chat.id}`,
      running: false,
      account: on.used.id,
      accounts: ['main', 'alt'],
      accountNames: { main: 'Personal', alt: 'Work', alt2: 'Work Enterprise' },
      onAccount: on,
      queueHeld: held ? { until: on.waits?.until ?? null } : null,
      ...(on.own === CODEX && { provider: 'codex', accounts: [] }),
    };
    return { ...this.base, status: 'Idle', events, pending: [], session };
  }

  // The first chat was used before, the fresh one gets its session when it goes.
  saved = () => (this.state ? [{ sessionId: `s-${ACCOUNT_CHAT}`, title: this.rows()[0]?.title, cwd: '/repo' }] : []);

  rows = (): LiveChat[] =>
    [ACCOUNT_CHAT, this.fresh?.id ?? ''].flatMap((id) => {
      const chat = this.at(id);
      if (!chat) return [];
      const title = id !== ACCOUNT_CHAT ? LAST : this.state?.asks ? QUESTION : TITLE;
      return [
        {
          id,
          ...(!(chat === this.fresh && chat.on.waits) && { sessionId: `s-${id}` }),
          title,
          cwd: '/repo',
          provider: chat.on.own === CODEX ? 'codex' : 'claude',
          running: false,
          status: 'Idle',
          pending: 0,
          lastActive: Date.now(),
          ...(chat.on.waits && { waits: chat.on.waits }),
        } as LiveChat,
      ];
    });

  // The page of a new chat says the same as the chat.
  newChat(info: NewChatInfo): NewChatInfo {
    const { on } = this.state ?? {};
    if (on?.own === CODEX) return info;
    const accounts = [WORK, PERSONAL];
    return { ...info, accounts, onAccount: { ...home, ...(on?.waits && { waits: on.waits }) } };
  }

  // A new chat waits with its message, unless it was given the other account. False when nothing is full.
  start(id: string, text: string | undefined, account: string | undefined) {
    const { on } = this.state ?? {};
    if (!text || !on || (!on.waits && !account)) return false;
    const moved = account === PERSONAL.id;
    const said = moved ? this.event('user', text) : this.queued(text);
    this.fresh = { id, events: [said], on: moved ? { ...away, back: undefined } : on };
    this.wire.changed(id);
    return true;
  }

  // True for a command to one of these chats.
  take(id: string | null, msg: ClientMessage) {
    const chat = this.at(id);
    // These open another chat.
    if (!chat || ['new_session', 'open_session', 'view'].includes(msg.type)) return false;
    if (msg.type === 'set_account') this.move(chat, msg.account);
    else if (msg.type === 'hide_account') this.uses(chat, { ...chat.on, back: undefined, told: true });
    else if (msg.type === 'unqueue') this.keep(chat.events, (e) => e.id !== msg.id);
    else if (msg.type === 'unqueue_all') this.keep(chat.events, (e) => !msg.ids.includes(e.id));
    else if (msg.type === 'prompt' || msg.type === 'queue' || msg.type === 'steer')
      chat.events.push(chat.on.waits ? this.queued(msg.text, msg.id) : this.event('user', msg.text, { id: msg.id }));
    else return true;
    this.wire.changed(chat.id);
    return true;
  }

  private keep(events: ChatEvent[], stays: (e: ChatEvent) => boolean) {
    events.splice(0, events.length, ...events.filter(stays));
  }

  private move(chat: { events: ChatEvent[]; on: OnAccount }, account: string) {
    const on: OnAccount = account === PERSONAL.id ? away : home;
    const waiting = chat.events.filter((e) => e.kind === 'user' && e.queued);
    this.keep(chat.events, (e) => !waiting.includes(e));
    chat.events.push(this.event('system', `From here on ${on.used.name}`));
    for (const e of waiting) chat.events.push({ ...e, queued: false } as ChatEvent);
    this.uses(chat, on);
  }

  private uses(chat: { on: OnAccount }, on: OnAccount) {
    if (this.fresh && chat === this.fresh) this.fresh.on = on;
    else if (this.state) this.state.on = on;
  }
}
