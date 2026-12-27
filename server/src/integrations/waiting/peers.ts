import { z } from 'zod';
import { type Quiet, quietShape } from '../../../../shared/quiet.js';
import { onNetbird } from '../../../../shared/node/access.js';
import type { BoardWait } from '../../../../shared/protocol.js';
import { type Ended, NOTHING_ENDED } from './ended.js';
import { saidShape, type Said } from './morning.js';
import type { WaitingRow } from './rows.js';

const FIRST_RETRY_MS = 5_000;
const LAST_RETRY_MS = 60_000;
// An older Mac has no such list.
const NO_LIST_MS = 60 * 60_000;
// It pings every 20 seconds.
const QUIET_MS = 50_000;
const MAX_LINE = 1_000_000;

const text = z.string().max(20_000);
const button = z.object({
  id: text,
  label: text,
  reply: z.literal(true).optional(),
  open: z.literal(true).optional(),
});
const row = z.object({
  chat: text,
  title: text,
  mac: text,
  since: z.number(),
  id: text,
  ask: text.default(''),
  asks: z.array(text).max(100),
  text,
  detail: text.optional(),
  buttons: z.array(button).max(10),
  picks: z.array(text).max(10).optional(),
  build: z.object({ run: text, task: z.number().optional(), line: text.optional() }).optional(),
  ofTask: z.literal(true).optional(),
});
const boardWait = z.object({
  kind: z.enum(['question', 'failed', 'built', 'plan']),
  cards: z.array(text).max(500),
  head: text,
  text,
  button: text,
  chat: text,
  run: text.optional(),
  at: z.number(),
});
const end = z.object({ chat: text, title: text, mac: text, line: text, at: z.number() });
// An older Mac sends only its rows and what is seen there.
const list = z.object({
  rows: z.array(row).max(500),
  seen: z.array(text).max(1000),
  mac: text.optional(),
  quiet: quietShape.optional(),
  phone: z.number().optional(),
  ended: z.object({ failed: z.array(end).max(500), built: z.array(end.extend({ run: text })).max(500) }).optional(),
  said: saidShape.optional(),
  board: z.array(boardWait).max(500).optional(),
});

// What a Mac tells the others: its chats that wait, and the requests you look at there, which ring nowhere.
// quiet: the hours of the quiet nights it has. phone: the `at` of those the phone has.
// ended: what ended there since the evening before. said: the message of the morning it has.
// board: what waits there of the tasks of the Board.
export type OwnRows = {
  rows: WaitingRow[];
  seen: string[];
  mac?: string;
  quiet?: Quiet;
  phone?: number;
  ended?: Ended;
  said?: Said;
  board?: BoardWait[];
};

type Peer = { rows: WaitingRow[]; seen: string[]; ended: Ended; board: BoardWait[]; up: boolean };
type Deps = {
  find: () => Promise<string[]>;
  changed: () => void;
  // The Mac is back, with its list.
  back: (url: string) => void;
  heard: (url: string, own: Pick<OwnRows, 'mac' | 'quiet' | 'phone' | 'said'>) => void;
};

// The chats that wait on the other Macs, each over a stream of its own.
export class Peers {
  private all = new Map<string, Peer>();
  private stop: (() => void) | undefined;

  constructor(private d: Deps) {}

  start() {
    if (this.stop) return;
    this.stop = onNetbird(() => void this.look());
    void this.look();
  }

  // One that went away keeps its rows, so you can still answer them.
  rows = () => [...this.all.values()].flatMap((p) => p.rows);
  seen = () => [...this.all.values()].flatMap((p) => p.seen);
  ended = () => [...this.all.values()].map((p) => p.ended);
  board = () => [...this.all.values()].flatMap((p) => (p.up ? p.board : []));
  up = (url: string) => this.all.get(url)?.up === true;
  urls = () => [...this.all.keys()];

  private async look() {
    for (const url of await this.d.find().catch(() => [])) {
      if (this.all.has(url)) continue;
      const peer: Peer = { rows: [], seen: [], ended: NOTHING_ENDED, board: [], up: false };
      this.all.set(url, peer);
      void this.follow(url, peer);
    }
  }

  private async follow(url: string, peer: Peer) {
    let wait = FIRST_RETRY_MS;
    for (;;) {
      const had = await this.read(url, peer).catch(() => 'dropped' as const);
      const was = peer.up;
      peer.up = false;
      if (was) this.d.changed();
      if (was) wait = FIRST_RETRY_MS;
      await Bun.sleep(had === 'none' ? NO_LIST_MS : wait);
      wait = Math.min(wait * 2, LAST_RETRY_MS);
    }
  }

  private take(url: string, peer: Peer, data: string) {
    const got = list.safeParse(JSON.parse(data));
    if (!got.success) return;
    peer.rows = got.data.rows.map((r) => ({ ...r, from: url }));
    peer.seen = got.data.seen;
    const { failed, built } = got.data.ended ?? NOTHING_ENDED;
    const from = <E extends object>(e: E) => ({ ...e, from: url });
    peer.ended = { failed: failed.map(from), built: built.map(from) };
    peer.board = (got.data.board ?? []).map(from);
    this.d.heard(url, got.data);
    const back = !peer.up;
    peer.up = true;
    this.d.changed();
    if (back) this.d.back(url);
  }

  async read(url: string, peer: Peer): Promise<'none' | 'dropped'> {
    const stop = new AbortController();
    let quiet = setTimeout(() => stop.abort(), QUIET_MS);
    try {
      const res = await fetch(`${url}/api/waiting?peer=1`, { redirect: 'error', signal: stop.signal });
      const streams = res.headers.get('content-type')?.startsWith('text/event-stream');
      if (!res.ok || !streams || !res.body) {
        await res.body?.cancel();
        return res.status === 404 ? 'none' : 'dropped';
      }
      let left = '';
      const words = new TextDecoder();
      for await (const part of res.body) {
        clearTimeout(quiet);
        quiet = setTimeout(() => stop.abort(), QUIET_MS);
        const frames = (left + words.decode(part, { stream: true })).split('\n\n');
        left = frames.pop() ?? '';
        if (left.length > MAX_LINE) return 'dropped';
        for (const f of frames) if (f.startsWith('data: ')) this.take(url, peer, f.slice('data: '.length));
      }
      return 'dropped';
    } finally {
      clearTimeout(quiet);
      stop.abort();
    }
  }
}
