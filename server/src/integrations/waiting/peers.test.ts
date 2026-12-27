import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, expect, it } from 'bun:test';
import type { BannerLine } from '../../../../shared/node/banner.js';
import type { LiveChat, PendingPermission } from '../../../../shared/protocol.js';
import { ownStream } from './stream.js';
import { DEFAULT_QUIET } from '../../../../shared/quiet.js';
import { Waiting } from './waiting.js';

const chat = (id: string, lastActive: number): LiveChat => {
  const request: PendingPermission = {
    id: `p-${id}`,
    kind: 'permission',
    toolName: 'Bash',
    title: 'Can it run this command?',
    input: { command: 'ls' },
    canAlwaysAllow: false,
  };
  const base = { id, sessionId: id, cwd: '/shop', title: id, running: true, status: '' };
  return { ...base, lastActive, pending: 1, asks: [request.id], request };
};

const stops: (() => unknown)[] = [];
afterEach(() => {
  for (const s of stops.splice(0)) s();
});

let clock = new Date(2027, 0, 13, 12).getTime();
function mac(name: string, chats: LiveChat[], peers: string[], seen: string[] = []) {
  const live = { chats: new Map(chats.map((c) => [c.id, c])), runs: [] };
  const sent: BannerLine[] = [];
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'peers-'));
  const w = new Waiting({
    live,
    onScreen: () => new Set(seen),
    host: { req: async () => null as never },
    muted: async () => false,
    mac: () => name,
    app: 'http://app',
    banner: (line) => sent.push(line) > 0,
    push: async () => false,
    desktop: () => false,
    dir,
    quiet: path.join(dir, 'quiet.json'),
    now: () => clock,
    phoneSeen: () => true,
    peers: async () => peers,
  });
  const server = Bun.serve({
    port: 0,
    hostname: '127.0.0.1',
    idleTimeout: 0,
    fetch: (req) => ownStream(req, w.follow),
  });
  stops.push(() => server.stop(true));
  return { w, live, sent, server, url: `http://127.0.0.1:${server.port}` };
}

async function until(ok: () => boolean) {
  for (let i = 0; i < 200 && !ok(); i++) await Bun.sleep(10);
  expect(ok()).toBe(true);
}

it('shows the chats of the other Mac, never passes them on, and keeps them when it goes away', async () => {
  const laptop = mac('Laptop', [chat('booking', 1), chat('looked-at', 0)], [], ['looked-at']);
  await laptop.w.update();
  const studio = mac('Studio', [chat('cards', 2)], [laptop.url]);
  studio.w.start();
  const first = () => studio.sent.flatMap((l) => ('title' in l && l.id === 'waiting-first' ? [l] : [])).at(-1);
  await until(() => first()?.title === 'booking, on Laptop');
  expect(first()?.url).toBe(`${laptop.url}/?chat=booking`);

  const own: string[][] = [];
  studio.w.follow((o) => own.push(o.rows.map((r) => r.title)));
  expect(own).toEqual([['cards']]);

  laptop.server.stop(true);
  await Bun.sleep(50);
  await studio.w.update();
  expect(first()?.title).toBe('booking, on Laptop');
});

it('takes a chat away that was answered on its own Mac', async () => {
  const laptop = mac('Laptop', [chat('booking', 1)], []);
  await laptop.w.update();
  const studio = mac('Studio', [], [laptop.url]);
  studio.w.start();
  await until(() => studio.sent.some((l) => 'title' in l));
  laptop.live.chats.clear();
  await laptop.w.update();
  await until(() => {
    const last = studio.sent.at(-1);
    return last !== undefined && 'remove' in last;
  });
});

it('takes newer hours from another Mac, never older ones, and names a Mac that is away', async () => {
  const laptop = mac('Laptop', [], []);
  const studio = mac('Studio', [], [laptop.url]);
  studio.w.start();
  await laptop.w.update();
  await studio.w.hours.take({ ...DEFAULT_QUIET, from: 20, at: 5 });
  laptop.w.hours.phoneHas(5);
  await laptop.w.update();
  await until(() => studio.w.hours.behind().join() === 'Laptop');
  expect(studio.w.hours.read().from).toBe(20);

  await laptop.w.hours.take({ ...DEFAULT_QUIET, from: 23, at: 9 });
  await laptop.w.update();
  await until(() => studio.w.hours.read().from === 23);
  expect(studio.w.hours.behind()).toEqual(['Your phone']);
  expect(await studio.w.hours.take({ ...DEFAULT_QUIET, from: 20, at: 8 })).toBe(false);

  laptop.server.stop(true);
  await studio.w.hours.change({ ...DEFAULT_QUIET, to: 6 });
  expect(studio.w.hours.behind()).toEqual(['Your phone', 'Laptop']);
  expect(studio.w.hours.read().at).toBeGreaterThan(9);
});

it('shows the message of the morning on each Mac once, also one that wakes later, until it is opened on one', async () => {
  const shown = (m: ReturnType<typeof mac>) =>
    m.sent.flatMap((l) =>
      'title' in l && l.id === 'morning' ? [l.title] : 'remove' in l && l.remove === 'morning' ? ['gone'] : [],
    );
  clock = new Date(2027, 0, 14, 7).getTime();
  const mini = mac('Mini', [], []);
  const laptop = mac('Laptop', [], [mini.url]);
  await mini.w.say({ title: 'Lin waits for your answer', text: 'Then a chat.' });
  expect(shown(mini)).toEqual(['Lin waits for your answer']);
  clock = new Date(2027, 0, 14, 9).getTime();
  laptop.w.start();
  await until(() => shown(laptop).length === 1);
  mini.w.opened();
  await mini.w.update();
  await until(() => shown(laptop).length === 2);
  expect([shown(mini), shown(laptop)]).toEqual(Array(2).fill(['Lin waits for your answer', 'gone']));
});

it('gives the apps the chats of the other Mac as cards, and sends an answer there without more words', async () => {
  const laptop = mac('Laptop', [chat('booking', 1)], []);
  await laptop.w.update();
  const studio = mac('Studio', [chat('cards', 2)], [laptop.url]);
  studio.w.start();
  await until(() => studio.w.others().rows.length === 1);
  const [card] = studio.w.others().rows;
  expect(card).toEqual({
    chat: 'booking',
    title: 'booking',
    mac: 'Laptop',
    from: laptop.url,
    row: `${laptop.url} booking`,
    request: 'p-booking',
    head: 'booking needs you',
    text: 'On Laptop. Can it run this command?',
    detail: 'ls',
    code: true,
    buttons: [
      { id: 'deny', label: 'Deny' },
      { id: 'allow', label: 'Allow' },
    ],
  });
  expect(studio.w.press({ row: card.row, request: 'gone', button: 'allow' })).toBe(false);
  // The Mac is away, so the answer is kept and its card is gone.
  laptop.server.stop(true);
  expect(studio.w.press({ row: card.row, request: card.request, button: 'allow' })).toBe(true);
  await studio.w.update();
  expect(studio.w.others().rows).toEqual([]);
});
