import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { beforeEach, describe, expect, it } from 'bun:test';
import type { BuildView, ChatRun, LiveChat, PendingPermission } from '../../../../shared/protocol.js';
import type { BannerLine } from '../../../../shared/node/banner.js';
import type { PushExtra } from '../../../../shared/node/pushPayload.js';
import cases from '../../../../shared/fixtures/ask-words.json' with { type: 'json' };
import type { Quiet } from '../../../../shared/quiet.js';
import { writeJsonSync } from '../../../../shared/node/json.js';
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

let dir = '';
let sent: BannerLine[] = [];
let open = true;
let pushed: ({ title: string; chat: string; body: string } & PushExtra)[] = [];
let atMac = false;
const live = { chats: new Map<string, LiveChat>(), runs: [] as ChatRun[] };
let screen = new Set<string>();
let view: Partial<BuildView> = {};
let now = 0;
let kinds = { needs: true, finished: true, failed: true };
const hours = (q: Partial<Quiet>) =>
  writeJsonSync(path.join(dir, 'quiet.json'), { on: true, from: 22, to: 7, ring: false, at: 1, ...q });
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
    push: async (title, chat, body, _url, _actions, extra) => {
      pushed.push({ title, chat, body, ...extra });
      return true;
    },
    desktop: () => atMac,
    dir,
    quiet: path.join(dir, 'quiet.json'),
    now: () => now,
    kinds: () => kinds,
  });

// What was sent since the last look, as "place: words", with ! for a sound.
async function look(w: Waiting) {
  sent = [];
  await w.update();
  return sent.map((l) =>
    'clear' in l
      ? 'all gone'
      : 'remove' in l
        ? `${l.remove}: gone`
        : `${l.id}${l.silent ? '' : '!'}: ${l.id === 'waiting-line' ? l.body : l.title}`,
  );
}

beforeEach(() => {
  dir = fs.mkdtempSync(path.join(os.tmpdir(), 'waiting-'));
  now = new Date(2027, 0, 13, 12).getTime();
  kinds = { needs: true, finished: true, failed: true };
  open = true;
  pushed = [];
  atMac = false;
  screen = new Set();
  live.runs = [];
  view = { parts: [], steps: [], questions: [] };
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

describe('a quiet night', () => {
  const at = (day: number, h: number) => new Date(2027, 0, day, h).getTime();

  it('clears the places, shows nothing new and leaves it in the menu', async () => {
    const w = server();
    set(chat(1));
    await look(w);
    now = at(13, 22);
    set(chat(1), chat(2));
    expect(await look(w)).toEqual(['all gone', 'waiting-first: gone', 'waiting-line: gone']);
    set(chat(1), chat(2), chat(3));
    expect(await look(w)).toEqual([]);
    expect(w.list().map((r) => r.title)).toEqual(['Chat 1', 'Chat 2', 'Chat 3']);
  });

  it('rings with the switch on', async () => {
    hours({ ring: true });
    const w = server();
    set(chat(1));
    await look(w);
    now = at(13, 23);
    expect(await look(w)).toEqual(['all gone', 'waiting-first: Chat 1, on Studio', 'waiting-line: gone']);
    set(chat(1), chat(2));
    expect(await look(w)).toEqual(['waiting-line!: Chat 2 waits too']);
  });

  it('is told to a menu bar app that starts later', async () => {
    now = at(13, 23);
    const w = server();
    open = false;
    await w.update();
    open = true;
    expect((await look(w))[0]).toBe('all gone');
  });
});

describe('the morning after a quiet night', () => {
  const at = (day: number, h: number, m = 0) => new Date(2027, 0, day, h, m).getTime();
  const say = (w: Waiting) => w.say({ title: 'Lin waits for your answer', text: 'Then two chats that wait.' });
  const failed = chat(7, {
    pending: 0,
    asks: undefined,
    request: undefined,
    failed: true,
    unseen: true,
    running: false,
  });
  const run = { id: 'r', kind: 'build', engine: true, chatId: 'c8', state: 'done', title: 'Build: Shop' } as ChatRun;

  // Two chats wait and one failed, a build ended, and it is 07:00.
  async function night() {
    now = at(13, 23);
    const w = server();
    set(chat(1), chat(2));
    await w.update();
    now = at(14, 7);
    set(
      chat(1),
      chat(2),
      { ...failed, lastActive: at(14, 2) },
      { ...failed, id: 'c8', failed: false, lastActive: at(14, 3) },
    );
    live.runs = [{ ...run, endedAt: at(14, 3) }];
    return w;
  }

  it('shows one message and nothing else, also after a restart', async () => {
    view = {
      parts: [],
      steps: [],
      screens: [{ real: {} }, { real: {} }, { real: {}, accepted: true }, {}] as BuildView['screens'],
      tasks: [{ state: 'aside' }, { state: 'done' }] as BuildView['tasks'],
    };
    const w = await night();
    expect(await look(w)).toEqual([]);
    expect(w.forMorning(at(13, 17))).toEqual({
      chats: [
        { id: 'c1', title: 'Chat 1', mac: 'Studio', ask: 'request', text: 'Can it run this command?' },
        { id: 'c2', title: 'Chat 2', mac: 'Studio', ask: 'request', text: 'Can it run this command?' },
      ],
      failed: [{ chat: 'c7', title: 'Chat 7', mac: 'Studio', line: '', at: at(14, 2) }],
      built: [
        {
          chat: 'c8',
          run: 'r',
          title: 'Shop',
          mac: 'Studio',
          line: 'Two screens to look at. One task was set aside.',
          at: at(14, 3),
        },
      ],
    });
    kinds.needs = false;
    sent = [];
    await say(w);
    expect(sent).toMatchObject([{ id: 'morning', url: 'http://app/?view=go' }]);
    kinds.needs = true;
    expect(await look(w)).toEqual([]);
    expect(await look(server())).toEqual(['waiting-first: gone', 'waiting-line: gone']);
  });

  it('puts the chats back without a sound once you opened it, and tells the phone', async () => {
    const w = await night();
    await say(w);
    pushed = [];
    expect(w.press({ place: 'morning', button: 'open' })).toBe(true);
    expect(await look(w)).toEqual([
      'morning: gone',
      'waiting-first: Chat 1, on Studio',
      'waiting-line: Chat 2 waits too',
    ]);
    expect(pushed).toMatchObject([{ kind: 'answered', ask: 'morning:2027-01-14' }]);
    w.opened();
    expect(pushed).toHaveLength(1);
  });

  it('shows a new request by day, and after a swipe the others with it', async () => {
    const w = await night();
    await say(w);
    set(chat(1, { asks: ['p1', 'new'] }), chat(2));
    expect(await look(w)).toEqual(['waiting-first!: Chat 1, on Studio']);
    set(chat(1), chat(2));
    expect(await look(w)).toEqual(['waiting-first: gone']);
    w.press({ place: 'morning', button: 'dismiss' });
    expect(await look(w)).toEqual([]);
    set(chat(1), chat(2), chat(3));
    expect(await look(w)).toEqual([
      'waiting-first: Chat 1, on Studio',
      'waiting-line!: 2 more chats wait: Chat 2 and Chat 3',
    ]);
  });

  it('rings for the chats by itself when no message comes within five minutes', async () => {
    const w = await night();
    for (now = at(14, 7); now < at(14, 7, 4); now += 5000) expect(await look(w)).toEqual([]);
    // The Mac slept.
    now = at(14, 9);
    expect(await look(w)).toEqual([]);
    const all: string[] = [];
    for (; now < at(14, 9, 2); now += 5000) all.push(...(await look(w)));
    expect(all).toEqual(['waiting-first!: Chat 1, on Studio', 'waiting-line: Chat 2 waits too']);
  });
});

it('shows nothing while Needs you is off, and no old sound when it is on again', async () => {
  const w = server();
  kinds.needs = false;
  set(chat(1));
  expect(await look(w)).toEqual(['waiting-first: gone', 'waiting-line: gone']);
  kinds.needs = true;
  expect(await look(w)).toEqual(['waiting-first: Chat 1, on Studio']);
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
    why: 'blocked',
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
    view = { parts: [], steps: [], questions: [{ kind: 'task', task: 2, needs: { text: 'Which colour?' } }] };
    set(building);
    await look(server());
    expect(sent[0]).toMatchObject({ title: 'Chat 1, on Studio', subtitle: 'Which colour?' });
    expect(pushed).toMatchObject([
      {
        title: 'Build needs you in shop',
        body: 'Task 2: Which colour?',
        ask: 'run:r:5:2',
        run: 'r',
        question: { task: 2 },
      },
    ]);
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

describe('the phone', () => {
  const told = () => {
    const all = pushed.map((p) => `${p.kind}${p.quiet ? ' quietly' : ''}: ${p.ask}`);
    pushed = [];
    return all;
  };

  it('hears of each new chat once, and when it is answered, also after a restart', async () => {
    const w = server();
    set(chat(1), chat(2));
    await w.update();
    expect(pushed[0]).toMatchObject({ kind: 'needs', target: { id: 'c1' }, sessionId: 's1', request: { id: 'p1' } });
    expect(told()).toEqual(['needs: p1', 'needs: p2']);
    const again = server();
    set(chat(2));
    await again.update();
    expect(pushed[0]).toMatchObject({ title: '', target: { type: 'chat', id: 'c1' } });
    expect(told()).toEqual(['answered: p1']);
    await again.update();
    expect(told()).toEqual([]);
  });

  it('keeps a chat you only look at, and is quiet about one you left', async () => {
    const w = server();
    set(chat(1));
    await w.update();
    screen = new Set(['c1', 'c2']);
    set(chat(1), chat(2));
    await w.update();
    expect(told()).toEqual(['needs: p1']);
    screen = new Set();
    await w.update();
    expect(told()).toEqual(['needs quietly: p2']);
  });

  it('is quiet while you use the Mac, and names the next request of the same chat', async () => {
    const w = server();
    atMac = true;
    set(chat(1));
    await w.update();
    set(chat(1, { asks: ['p9'], request: { id: 'p9', kind: 'question', questions: [] } }));
    atMac = false;
    await w.update();
    expect(told()).toEqual(['needs quietly: p1', 'answered: p1', 'needs: p9']);
  });

  it('asks with the shared question and what it is about', async () => {
    for (const c of cases) {
      set(chat(1, { asks: [c.name], request: c.request as PendingPermission }));
      await server().update();
      expect(pushed.at(-1)?.body).toBe(c.line);
    }
  });
});
