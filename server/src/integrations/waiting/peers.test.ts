import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, expect, it } from 'bun:test';
import type { BannerLine } from '../../../../shared/node/banner.js';
import type { LiveChat, PendingPermission } from '../../../../shared/protocol.js';
import { ownStream } from './stream.js';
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

function mac(name: string, chats: LiveChat[], peers: string[], seen: string[] = []) {
  const live = { chats: new Map(chats.map((c) => [c.id, c])), runs: [] };
  const sent: BannerLine[] = [];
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
    dir: fs.mkdtempSync(path.join(os.tmpdir(), 'peers-')),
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
