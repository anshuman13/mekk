import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, expect, it } from 'bun:test';
import { parsePlan } from '../../../../shared/build/plan/plan.js';
import { refunds } from '../../../../shared/build/plan/testPlan.js';
import type { BuildFeature, BuildView, ChatRun, LiveChat } from '../../../../shared/protocol.js';
import { STOPPED_BY_YOU } from '../../session/build/runs.js';
import { writePlanFile } from '../../session/build/plan/planFiles.js';
import { ownStream } from './stream.js';
import { Waiting } from './waiting.js';

let dir = '';
let views: Record<string, Partial<BuildView>> = {};
let reads = 0;
const stops: (() => unknown)[] = [];
beforeEach(() => {
  dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'board-waits-')));
  views = {};
  reads = 0;
});
afterEach(() => {
  for (const s of stops.splice(0)) s();
  fs.rmSync(dir, { recursive: true, force: true });
});

const chat = (id: string, more: Partial<LiveChat> = {}): LiveChat => ({
  ...{ id, sessionId: `s-${id}`, cwd: dir, title: id, running: false, status: '', lastActive: 1, pending: 0 },
  ...more,
});
const run = (chatId: string, more: Partial<ChatRun> = {}): ChatRun => ({
  ...{ id: `r-${chatId}`, kind: 'build', engine: true, sessionId: `s-${chatId}`, chatId, title: `Build: ${chatId}` },
  ...{ what: '', startedAt: 1, endedAt: null, state: 'running', why: '', round: 0, max: 0, nextAt: null, rounds: [] },
  ...{ needsYou: false, ...more },
});
const part = (name: string, more: Partial<BuildFeature> = {}): BuildFeature => ({
  ...{ id: name, card: `card-${name}`, name, state: 'done', done: 1, tasks: [1], screens: [], works: [], ...more },
});
const notBuilt = (why: string) => ({ state: 'waiting' as const, notBuilt: { why, acts: [] } });
const asks = (task: number, text: string) => ({ kind: 'task' as const, task, needs: { text } });

function mac(chats: LiveChat[], runs: ChatRun[], peers: string[] = []) {
  const live = { chats: new Map(chats.map((c) => [c.id, c])), runs };
  const w = new Waiting({
    live,
    onScreen: () => new Set(chats.map((c) => c.id)),
    host: {
      req: async (m) => {
        reads++;
        const id = ('run' in m && m.run) || '';
        return { steps: [], questions: [], ...views[`${id}`] } as never;
      },
    },
    muted: async () => true,
    mac: () => 'Studio',
    app: 'http://app',
    banner: () => true,
    push: async () => false,
    desktop: () => false,
    dir: fs.mkdtempSync(path.join(dir, 'state-')),
    quiet: path.join(dir, 'quiet.json'),
    peers: async () => peers,
  });
  return { w, live };
}
const heads = (w: Waiting) => w.boardWaits().map((r) => r.head);

function savePlan(session: string) {
  const parsed = parsePlan(JSON.stringify(refunds()));
  if ('problem' in parsed) throw new Error(parsed.problem);
  const parts = parsed.plan.parts.slice(0, 1).map((p) => ({ ...p, card: 'card-plan', name: 'Winter prices' }));
  writePlanFile(dir, { chat: session, at: 1, plan: { ...parsed.plan, parts }, spec: '', drawn: {}, now: {}, said: 5 });
}

it('has a question first, then what failed, what is built and a plan, and of two the one that waits longest', async () => {
  const ended = (at: number) => ({ state: 'done' as const, endedAt: at });
  savePlan('s-plan');
  views = {
    'r-new': { parts: [part('New')] },
    'r-old': { parts: [part('Old')] },
    'r-both': { parts: [part('Fine'), part('Book'), part('Also'), part('Mail', notBuilt('The mail was refused.'))] },
    'r-ask': { parts: [part('Reminder', { state: 'running', tasks: [1, 2] })], questions: [asks(2, 'When?')] },
  };
  const { w } = mac(
    [
      chat('new', { unseen: true }),
      chat('old', { unseen: true }),
      chat('both', { unseen: true }),
      chat('ask'),
      chat('plan', { asks: ['plan:refunds:5'], pending: 1 }),
    ],
    [run('new', ended(9)), run('old', ended(3)), run('both', ended(6)), run('ask', { needsYou: true })],
  );
  await w.update();
  expect(heads(w)).toEqual([
    'Reminder has a question',
    'Mail was not built',
    'Old is built',
    'Fine and 2 more are built',
    'New is built',
    'Winter prices has a plan',
  ]);
  const [question, failed] = w.boardWaits();
  expect(question).toMatchObject({
    text: 'When?',
    button: 'Answer',
    chat: 'ask',
    run: 'r-ask',
    cards: ['card-Reminder'],
  });
  expect(failed).toMatchObject({ text: 'The mail was refused.', button: 'See why' });
  const before = reads;
  await w.update();
  expect(reads).toBe(before);
});

it('leaves out an opened build, one you stopped, what you left out, and a build without tasks of the Board', async () => {
  const done = { state: 'done' as const, endedAt: 2 };
  views = {
    'r-opened': { parts: [part('Opened')] },
    'r-stopped': { parts: [part('Stopped')] },
    'r-out': { parts: [part('Out', { state: 'waiting', notBuilt: { why: '', out: true, acts: [] } })] },
    'r-spec': { parts: [part('Spec', { card: undefined })] },
  };
  const { w } = mac(
    [chat('opened'), chat('stopped', { unseen: true }), chat('out', { unseen: true }), chat('spec', { unseen: true })],
    [run('opened', done), run('stopped', { ...done, why: STOPPED_BY_YOU }), run('out', done), run('spec', done)],
  );
  await w.update();
  expect(heads(w)).toEqual([]);
});

it('has the question of a build for the night, also one of the agent of its task', async () => {
  const until = Date.now() + 3_600_000;
  const parts = [part('Night', { state: 'running' })];
  views = {
    'r-night': { parts, questions: [asks(1, 'Which one?')] },
    'r-held': { parts, questions: [{ kind: 'request', task: 1, request: 'p', needs: { text: 'May it run this?' } }] },
  };
  const held = run('held', { until });
  const { id, kind, state, why, nextAt, round, needsYou } = held;
  const { w } = mac(
    [chat('night'), chat('held', { quiet: 1, pending: 1, run: { id, kind, state, why, nextAt, round, needsYou } })],
    [run('night', { until, needsYou: true }), held],
  );
  await w.update();
  expect(w.boardWaits().map((r) => r.text)).toEqual(['Which one?', 'May it run this?']);
});

it('has what waits on another Mac, with its address, while that Mac is there', async () => {
  views = { 'r-far': { parts: [part('Far')] } };
  const far = mac([chat('far', { unseen: true })], [run('far', { state: 'done', endedAt: 2 })]);
  await far.w.update();
  const server = Bun.serve({
    port: 0,
    hostname: '127.0.0.1',
    idleTimeout: 0,
    fetch: (req) => ownStream(req, far.w.follow),
  });
  stops.push(() => server.stop(true));
  const url = `http://127.0.0.1:${server.port}`;
  const { w } = mac([], [], [url]);
  w.start();
  const until = async (n: number) => {
    for (let i = 0; i < 300 && w.boardWaits().length !== n; i++) await Bun.sleep(10);
    return w.boardWaits();
  };
  expect(await until(1)).toMatchObject([{ head: 'Far is built', from: url }]);
  void server.stop(true);
  expect(await until(0)).toEqual([]);
});
