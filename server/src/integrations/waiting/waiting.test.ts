import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { beforeEach, describe, expect, it } from 'bun:test';
import type { BuildView, ChatRun, LiveChat, PendingPermission } from '../../../../shared/protocol.js';
import type { BannerLine } from '../../../../shared/node/banner.js';
import { Rang } from './rang.js';
import { Waiting } from './waiting.js';

const chat = (n: number, more: Partial<LiveChat> = {}): LiveChat => {
  const request: PendingPermission = {
    id: `p${n}`,
    kind: 'permission',
    toolName: 'Bash',
    title: 'Can it run this command?',
    input: { command: `run ${n}` },
    canAlwaysAllow: false,
  };
  const base = { id: `c${n}`, sessionId: `s${n}`, cwd: '/shop', title: `Chat ${n}`, running: true, status: '' };
  return { ...base, lastActive: n, pending: 1, asks: [request.id], request, ...more };
};

let file = '';
let sent: BannerLine[] = [];
let open = true;
const live = { chats: new Map<string, LiveChat>(), runs: [] as ChatRun[] };
let screen = new Set<string>();
let view: Partial<BuildView> = {};
const set = (...chats: LiveChat[]) => {
  live.chats = new Map(chats.map((c) => [c.id, c]));
};
const server = () =>
  new Waiting({
    live,
    onScreen: () => screen,
    host: { req: async () => view as never },
    muted: async (id) => id === 'muted',
    mac: () => 'Studio',
    app: 'http://app',
    banner: (line) => {
      if (open) sent.push(line);
      return open;
    },
    rang: new Rang(file),
  });

// What was sent since the last look, as "place: words", with ! for a sound.
async function look(w: Waiting) {
  sent = [];
  await w.update();
  return sent.map((l) =>
    'remove' in l
      ? `${l.remove}: gone`
      : `${l.id}${l.silent ? '' : '!'}: ${l.id === 'waiting-line' ? l.body : l.title}`,
  );
}

beforeEach(() => {
  file = path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'waiting-')), 'rang.json');
  open = true;
  screen = new Set();
  live.runs = [];
  view = { questions: [] };
  set();
});

describe('the two places', () => {
  it('shows one, two and two for one, two and eight chats', async () => {
    const w = server();
    set(chat(1));
    expect(await look(w)).toEqual(['waiting-first!: Chat 1, on Studio', 'waiting-line: gone']);
    set(chat(1), chat(2));
    expect(await look(w)).toEqual(['waiting-line!: Chat 2 waits too']);
    set(...[1, 2, 3, 4, 5, 6, 7, 8].map((n) => chat(n)));
    expect(await look(w)).toEqual(['waiting-line!: 7 more chats wait: Chat 2, Chat 3, Chat 4 and 4 more']);
  });

  it('takes an answered chat away and moves the next one up without a sound', async () => {
    const w = server();
    set(chat(1), chat(2));
    await look(w);
    set(chat(1, { pending: 0, asks: undefined, request: undefined }), chat(2));
    expect(await look(w)).toEqual(['waiting-first: Chat 2, on Studio', 'waiting-line: gone']);
    set();
    expect(await look(w)).toEqual(['waiting-first: gone']);
  });

  it('rings once for each request, also after a restart', async () => {
    set(chat(1), chat(2));
    expect(await look(server())).toEqual(['waiting-first!: Chat 1, on Studio', 'waiting-line: Chat 2 waits too']);
    const again = server();
    expect(await look(again)).toEqual(['waiting-first: Chat 1, on Studio', 'waiting-line: Chat 2 waits too']);
    // A second request of the same chat, and one you had put off.
    set(chat(1, { pending: 2, asks: ['p1', 'x'] }), chat(2));
    expect(await look(again)).toEqual(['waiting-first!: Chat 1, on Studio']);
    set(chat(1, { pending: 2, asks: ['p1', 'x'] }), chat(2, { asks: ['p2@9'] }));
    expect(await look(again)).toEqual(['waiting-line!: Chat 2 waits too']);
  });

  it('leaves out a muted chat and one on a screen, which comes back without a sound', async () => {
    const w = server();
    screen = new Set(['c1']);
    set(chat(1), chat(2, { sessionId: 'muted' }));
    expect(await look(w)).toEqual(['waiting-first: gone', 'waiting-line: gone']);
    screen = new Set();
    expect(await look(w)).toEqual(['waiting-first: Chat 1, on Studio']);
  });

  it('keeps the sound for a menu bar app that is not there yet', async () => {
    const w = server();
    open = false;
    set(chat(1));
    await w.update();
    open = true;
    expect(await look(w)).toEqual(['waiting-first!: Chat 1, on Studio', 'waiting-line: gone']);
  });
});

describe('a build', () => {
  const run = {
    id: 'r',
    kind: 'build',
    engine: true,
    chatId: 'c1',
    sessionId: 's1',
    title: 'Build: Shop',
    needsYou: true,
    round: 0,
    rounds: [{ n: 1, at: 5, outcome: 'question', line: 'Colour: Which?' }],
  } as unknown as ChatRun;
  const building = chat(1, {
    pending: 0,
    asks: undefined,
    request: undefined,
    run: { needsYou: true, id: 'r' } as never,
  });

  it('shows its question', async () => {
    live.runs = [run];
    view = { questions: [{ kind: 'task', task: 2, needs: { text: 'Which colour?' } }] };
    set(building);
    await look(server());
    expect(sent[0]).toMatchObject({ title: 'Chat 1, on Studio', subtitle: 'Which colour?' });
  });

  it('comes at its stop time and rings then', async () => {
    const w = server();
    set(building);
    live.runs = [{ ...run, until: Date.now() + 60_000 }];
    expect(await look(w)).toEqual(['waiting-first: gone', 'waiting-line: gone']);
    live.runs = [{ ...run, until: Date.now() - 1 }];
    expect(await look(w)).toEqual(['waiting-first!: Chat 1, on Studio']);
  });
});
