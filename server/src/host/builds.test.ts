import { afterAll, afterEach, beforeAll, beforeEach, expect, setDefaultTimeout, test, vi } from 'bun:test';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { smallTask } from '../../../shared/build/plan/testPlan.js';
import * as assistant from '../integrations/assistant.js';
import type { HubRow } from '../integrations/assistant.js';
import * as ntfy from '../../../shared/node/ntfy.js';
import type { PushExtra } from '../../../shared/node/pushPayload.js';
import type { BuildAct, BuildPlan, BuildView, ChatRun, ClientMessage } from '../../../shared/protocol.js';
import type { BuildFlow } from '../../../shared/build/flow.js';
import { waitFor } from '../../../testing.js';
import { callTool, toolsFor } from '../agent/tools/index.js';
import type { AgentHost, TaskLink } from '../agent/types.js';
import { createRoutes } from '../http/routes.js';
import type { RouteDeps } from '../http/routeTypes.js';
import { Agent, fakeDriver } from '../session/build/engine/testAgent.js';
import type { AgentSession } from '../session/session.js';
import { profileOf, SETTINGS_FILE } from '../settings.js';
import { saveSample, type UsageKey } from '../usage/store.js';
import { sh, withoutPaseo } from '../workspace/testRepo.js';
import type { HostRequest } from './protocol.js';

setDefaultTimeout(30_000);
withoutPaseo();

// Bun keeps a module mock for every later test file, so the real module goes back after this one.
const registry = { ...(await import('../agent/registry.js')) };
type Act = (a: Agent, text: string) => unknown;
let acts: Record<number, Act[]> = {};
// The same for the steps of the end.
let talk: Act | undefined;
let stepActs: Partial<Record<TaskLink['kind'], Act[]>> = {};
let prompts: { task?: number; step?: string; session: string; text: string }[] = [];
let sessions = 0;
const given = (a: Agent, text: string) => {
  const task = a.host.task && a.kind === 'task' ? taskIn(a, text) : undefined;
  if (task) lastTask.set(a.session, task);
  prompts.push({ task, ...(a.host.task && a.kind !== 'task' && { step: a.kind }), session: a.session, text });
  if (a.host.task && a.kind !== 'task') return () => (stepActs[a.kind]?.shift() ?? ((x, t) => x.handIn(t)))(a, text);
  if (!task) return () => (talk ?? ((x) => x.ends()))(a, text);
  const next = acts[task]?.shift();
  const file = `${task}.txt`;
  return () => (next ? next(a, text) : existsSync(path.join(a.cwd, file)) ? a.finish() : a.doTask(file));
};
const lastTask = new Map<string, number>();
// The brief of a task names its file, and the one of a whole feature only the feature's.
const taskIn = (a: Agent, text: string) =>
  Number(/tasks\/(\d+)\.md/.exec(text)?.[1] ?? 0) ||
  allBuilds()
    .filter((b) => b.build.status === 'running' && / feature in |^The review found|which goes before/.test(text))
    .flatMap((b) => b.build.tasks.filter((t) => t.step === 'build'))[0]?.n ||
  lastTask.get(a.session);
// The folder of a session that is opened again.
const cwds = new Map<string, string>();
const claude = {
  ...registry.provider('claude'),
  verifyLimits: async () => undefined,
  driver: (cwd: string, resume?: string) => (host: AgentHost) =>
    fakeDriver(new Agent(host, resume ?? `${host.task ? 't' : 'c'}${++sessions}-${process.pid}`, cwd), given),
  transcripts: {
    path: () => '/',
    info: async (id: string) => ({ sessionId: id, title: '', cwd: cwds.get(id) ?? repo }),
    read: async () => [{ id: 'e', kind: 'assistant', text: 'Saved', at: 1 }],
  },
};
vi.mock('../agent/registry.js', () => ({
  ...registry,
  provider: (id: 'claude' | 'codex', ...rest: []) =>
    id === 'claude' ? claude : { ...registry.provider(id, ...rest), verifyLimits: async () => undefined },
  strategyOf: () => claude,
}));
afterAll(() => void vi.mock('../agent/registry.js', () => registry));

const { CodexDriver } = await import('../agent/codex/driver.js');
const { closeChat, createChat } = await import('./chats.js');
const { buildOp, flow, onEngine, stopBuild } = await import('./builds.js');
const { command } = await import('./commands.js');
const { allBuilds, runnerOf, startEngineBuild } = await import('./engine.js');
const { liveList, runs } = await import('./listing.js');
const { tellHeld } = await import('./night/morning.js');
const { get, live, tasks } = await import('./state.js');
const { restoreChats } = await import('./restore/restoreChats.js');
const { RESTORE } = await import('./restore/persist.js');

type Push = [title: string, chat: string, text: string, url: string, actions: string, extra: PushExtra];
const SPEC = '.mekk/specs/demo.md';
let root = '';
let repo = '';
let settings = '';
let chat: AgentSession;
const pushed = vi.spyOn(ntfy, 'pushNtfy').mockResolvedValue(undefined as never);

beforeAll(() => {
  settings = readFileSync(SETTINGS_FILE, 'utf8');
});
afterAll(() => {
  writeFileSync(SETTINGS_FILE, settings);
  pushed.mockRestore();
});
beforeEach(async () => {
  root = realpathSync(mkdtempSync(path.join(tmpdir(), 'builds-')));
  writeFileSync(SETTINGS_FILE, JSON.stringify({ ...JSON.parse(settings), roots: [root] }));
  repo = path.join(root, 'shop');
  mkdirSync(path.join(repo, '.mekk/specs'), { recursive: true });
  writeFileSync(path.join(repo, '.gitignore'), '.mekk\n');
  for (const args of [
    ['init', '-q'],
    ['add', '-A'],
    ['commit', '-q', '-m', 'Start'],
  ])
    sh(repo, ...args);
  acts = {};
  stepActs = {};
  talk = undefined;
  prompts = [];
  pushed.mockClear();
  chat = await createChat(repo);
  // Its first turn gives it a session.
  await chat.prompt('Hello');
  await waitFor(() => expect(chat.state.session.running).toBe(false));
});
afterEach(async () => {
  for (const b of allBuilds()) if (!['done', 'stopped'].includes(b.build.status)) stopBuild(b.id);
  await waitFor(() => expect(tasks.size).toBe(0));
  // A stopped build still removes its worktrees, which fails once the repo is gone.
  await until(() => expect(allBuilds().flatMap((b) => Object.keys(b.trees ?? {}))).toEqual([]));
  for (const l of [...live.values()]) closeChat(l.chat);
  rmSync(root, { recursive: true, force: true });
});

const spec = (tasks: string[], name = SPEC, check = '') =>
  writeFileSync(
    path.join(repo, name),
    `Goal: demo\n${check}\n\n## Tasks\n\n${tasks.map((t) => `- [ ] ${t}\n`).join('')}`,
  );
const say = (text: string, to = chat) => command(to, { type: 'prompt', text, id: crypto.randomUUID() });
const lines = (of = chat) => of.state.events.flatMap((e) => (e.kind === 'system' ? [e.text] : []));

const host = async (r: HostRequest) => {
  if (r.op === 'build') return buildOp(get(r.id), r);
  if (r.op === 'build_flow') return flow(get(r.id));
  if (r.op === 'plan') return get(r.id).plans.act(r.slug, r.act);
  throw new Error(`no ${r.op} here`);
};
async function request(route: string, method = 'GET', body?: unknown) {
  const { dispatch } = createRoutes({
    chats: () => new Map(liveList().map((c) => [c.id, c])),
    runs: () => runs.shown(),
    lastViewed: () => chat.id,
    streams: { get: () => undefined },
    handleCommand: (_: unknown, msg: ClientMessage, target: string) => command(get(target), msg),
    host: { req: host },
  } as unknown as RouteDeps);
  const url = new URL(`http://x${route}`);
  return dispatch(new Request(url, { method, ...(body ? { body: JSON.stringify(body) } : {}) }), url, '::1');
}
async function call<T>(method: string, route: string, body?: unknown) {
  const res = await request(route, method, body);
  return { status: res.status, body: (await res.json()) as T };
}
const q = (more = '') => `/api/build/run${more}?chat=${chat.id}`;
const view = async (run = '') => (await call<BuildView>('GET', `${q()}&run=${run}`)).body;
const act = async (a: BuildAct, run = '') => {
  const res = await call<{ error?: string }>('POST', `${q()}&run=${run}`, a);
  return res.status === 200 ? 'ok' : `${res.status} ${res.body.error}`;
};
const cmd = (msg: ClientMessage, to = chat) => call<{ error?: string }>('POST', `/api/cmd?chat=${to.id}`, msg);
const until = (check: () => unknown) => waitFor(check, { timeout: 15_000, interval: 10 });
const state = (want: string, run = '') => until(async () => expect((await view(run))?.state as string).toBe(want));
const taskIs = (n: number, want: string) =>
  until(async () => expect((await view())?.tasks[n - 1]?.state as string).toBe(want));
// A build as an earlier version of the app started it.
async function atStart(o: Partial<Parameters<typeof startEngineBuild>[1]>) {
  await chat.tree?.ensure();
  const cwd = chat.tree?.folder ?? repo;
  const { sessionId } = chat.state.session;
  const saved = { title: 'demo', cwd, home: repo, spec: path.join(repo, SPEC), chat: sessionId ?? '' };
  return startEngineBuild({ ...saved, provider: 'claude', runtime: 'claude-sdk' }, { chatId: chat.id, ...o });
}
const waits: Act = (a) => a.works();
const asks: Act = (a) => {
  a.blocked();
  a.ends();
};
const tool = (name: string, args: object) =>
  callTool(
    name,
    args,
    { cwd: repo, chatId: chat.state.session.sessionId, provider: 'claude', host: chat },
    toolsFor(false, true),
  );

test('/build with a spec runs in the chat itself, and reads as a normal run in the apps of today', async () => {
  spec(['One', 'Two']);
  acts[1] = [waits];
  const chats = live.size;
  const turns = prompts.length;
  say(`/build ${SPEC}`);
  await taskIs(1, 'building');
  expect(live.size).toBe(chats);

  const run = (await call<ChatRun[]>('GET', '/api/runs')).body.find((r) => r.chatId === chat.id);
  expect(run).toMatchObject({
    kind: 'build',
    state: 'running',
    phase: 'task',
    title: 'Build: demo',
    spec: SPEC,
    progress: '0 of 2',
    task: 'One',
    needsYou: false,
    sessionId: chat.state.session.sessionId,
  });
  expect(liveList().find((c) => c.id === chat.id)?.run).toMatchObject({
    kind: 'build',
    state: 'running',
    engine: true,
  });
  const flowNow = async () => (await call<BuildFlow>('GET', `/api/chat/build-flow?chat=${chat.id}`)).body;
  expect((await flowNow()).lanes[0].tasks).toMatchObject([
    { n: 1, text: 'One', state: 'working', step: 'build', agent: 'Helper 1' },
    { n: 2, state: 'waiting' },
  ]);

  // The buttons of today: Pause lets the task end, and Resume goes on.
  await cmd({ type: 'run', run: run?.id ?? '', op: 'pause' });
  expect(runs.get(run?.id)).toMatchObject({ state: 'running', pausing: true, why: 'Pausing after this task' });
  say('/build helpers 3');
  await until(() => expect(lines()).toContain('demo: runs up to 3 tasks at once'));
  await act({ op: 'message', task: 1, text: 'Go on' });
  await state('paused');
  expect(runs.get(run?.id)).toMatchObject({ state: 'paused', why: 'Paused by you', progress: '1 of 2' });
  await cmd({ type: 'run', run: run?.id ?? '', op: 'resume' });
  await state('done');
  expect(runs.get(run?.id)).toMatchObject({ state: 'done', why: '2 of 2 done', progress: '2 of 2' });
  expect(await flowNow()).toMatchObject({ merged: 2, total: 2 });
  expect(lines()).toContain('demo: the build ended, 2 of 2 tasks done');
  // The chat's agent had no turn, and its session is the same.
  expect(prompts.slice(turns).filter((p) => !p.task && !p.step)).toEqual([]);
  expect(prompts.slice(turns).flatMap((p) => p.step ?? [])).toEqual(['review', 'recap']);
  expect(readFileSync(path.join(repo, SPEC), 'utf8')).toContain('- [x] One\n- [x] Two');
  // The work is on the branch of the chat's own worktree, so the shared folder stays as it is.
  expect(sh(chat.tree?.dir ?? '', 'log', '--format=%s')).toContain('Add 2.txt');
  expect(sh(repo, 'status', '--porcelain')).toBe('');
});

test('Build all starts the plan with its parts, and a finished part leaves one line', async () => {
  const input = smallTask();
  const [part] = input.parts;
  const later = { ...part, id: 'second', name: 'A second part', screens: [] };
  await chat.plans.write({ ...input, check: 'true', parts: [part, later] });
  const plan = (await call<BuildPlan>('GET', `/api/build/plan?chat=${chat.id}`)).body;
  acts[2] = [asks];
  const approve = () =>
    call<{ error?: string }>('POST', `/api/build/plan?chat=${chat.id}&slug=${plan.slug}`, {
      op: 'approve',
      rev: plan.rev,
    });
  expect((await approve()).status).toBe(200);
  expect((await approve()).body.error).toContain('has started');
  await taskIs(2, 'blocked');
  const v = await view();
  expect(v).toMatchObject({ plan: plan.slug, check: 'true', title: plan.title, needsYou: true, running: [], next: [] });
  expect(v.base).toBe(sh(repo, 'rev-parse', 'HEAD').trim());
  expect(v.tasks[0]).toMatchObject({ what: part.notice, done: 'the review finds that it works' });
  expect(v.parts).toEqual([
    {
      id: part.id,
      name: part.name,
      text: part.notice,
      whole: true,
      state: 'done',
      tasks: [1],
      done: 1,
      screens: ['order'],
      works: ['You can see it'],
    },
    {
      id: 'second',
      name: 'A second part',
      text: part.notice,
      whole: true,
      state: 'running',
      tasks: [2],
      done: 0,
      screens: [],
      works: [],
    },
  ]);
  expect(v.tasks[1]).toMatchObject({ needs: { text: 'Which colour?' } });
  expect(lines()).toContain(`${plan.title}: ${part.name} is done. You can see it`);
});

// A plan of two parts: a drawn screen, and one without a screen.
async function drawnPlan(check: string) {
  const input = smallTask();
  const [part] = input.parts;
  const screens = [{ ...part.screens[0], change: 'layout' }];
  const later = { ...part, id: 'mail', name: 'The email', screens: [] };
  mkdirSync(path.join(repo, '.mekk/designs/grey-button'), { recursive: true });
  writeFileSync(
    path.join(repo, '.mekk/designs/grey-button/order.v1.html'),
    '<html data-state="filled"><meta name="design-without" content="empty, loading, failed"></html>',
  );
  await chat.plans.write({ ...input, check, parts: [{ ...part, screens }, later] });
  const plan = (await call<BuildPlan>('GET', `/api/build/plan?chat=${chat.id}`)).body;
  await call('POST', `/api/build/plan?chat=${chat.id}&slug=${plan.slug}`, { op: 'approve', rev: plan.rev });
}
test('a plan and an act add features to the build that goes on, and a waiting one can be paused', async () => {
  acts[1] = [waits, (a) => a.doTask('1.txt')];
  const own = path.join(repo, '.mekk/builds/list/button.md');
  stepActs.plan = [
    (a, text) => {
      writeFileSync(
        own,
        `${readFileSync(own, 'utf8')}\n## Tasks\n- [ ] Show the rows. \`rows.ts\`.\n- [ ] Sort them. \`sort.ts\`.\n`,
      );
      a.handIn(text);
    },
  ];
  await drawnPlan('true');
  await taskIs(1, 'building');
  const input = smallTask();
  const [part] = input.parts;
  const design = path.join(repo, '.mekk/designs/list');
  mkdirSync(design, { recursive: true });
  writeFileSync(path.join(design, 'list.v1.html'), '<html data-state="filled">The list</html>');
  const attach = {
    ...input,
    slug: 'list',
    title: 'The list',
    check: 'false',
    details: 'R1. Oldest first.',
    parts: [
      {
        ...part,
        id: 'button',
        name: 'The list page',
        screens: [{ ...part.screens[0], id: 'list', name: 'List', change: 'new' }],
        one_task: undefined,
      },
    ],
  };
  expect(await chat.plans.write(attach, { joins: true })).toBe('Added. The build makes it after what is there.');
  expect(lines().at(-1)).toBe('Grey button: The list page comes after what is there');
  const tasks = [{ text: 'Write the text', files: ['text.md'] }];
  expect(await act({ op: 'add_feature', name: 'Help page', text: 'It says how.', tasks })).toBe('ok');

  const v = await view();
  expect([v.builds.length, v.check]).toEqual([1, 'true']);
  expect(v.parts.map((p) => [p.id, p.name, p.state, p.tasks, p.screens])).toEqual([
    ['button', 'Refund button', 'running', [1], ['order']],
    ['mail', 'The email', 'waiting', [2], []],
    ['button-2', 'The list page', 'waiting', [], ['list']],
    ['help-page', 'Help page', 'waiting', [3], []],
  ]);
  expect(v.screens[1]).toMatchObject({ id: 'list', tasks: [], drawing: { version: 1, file: 'list.v1.html' } });
  expect((await request(`${q('/file')}&name=list.v1.html`)).status).toBe(200);
  // Its own spec no longer looks open.
  expect(readFileSync(path.join(repo, '.mekk/builds/list/build.md'), 'utf8')).not.toContain('- [ ]');

  expect(await act({ op: 'pause', feature: 'nope' })).toBe('409 The build has no such feature');
  expect(await act({ op: 'resume', feature: 'mail' })).toBe('409 This feature is not paused');
  expect(await act({ op: 'pause', feature: 'mail' })).toBe('ok');
  expect(await act({ op: 'pause', feature: 'mail' })).toBe('409 This feature is paused already');
  await act({ op: 'message', task: 1, text: 'Go on' });
  await state('paused');
  expect((await view()).parts.map((p) => p.state)).toEqual(['done', 'paused', 'waiting', 'waiting']);
  expect(await act({ op: 'pause', feature: 'button' })).toBe('409 This feature is finished');
  expect(prompts.some((p) => p.task === 2)).toBe(false);
  expect(await act({ op: 'resume', feature: 'mail' })).toBe('ok');
  await state('done');
  // The planning read the feature's own text and wrote its tasks there when its turn came, for one agent.
  const plans = prompts.filter((p) => p.step === 'plan');
  expect(plans).toHaveLength(1);
  expect(plans[0].text).toContain('The user agreed on this:\n\n# The list page');
  const end = await view();
  expect([end.done, end.parts[2].tasks]).toEqual([4, [4]]);
  expect(end.tasks[3].subtasks).toMatchObject([
    { name: 'Show the rows', done: true },
    { name: 'Sort them', done: true },
  ]);
  expect(end.screens[1].tasks).toEqual([4]);
  expect(prompts.find((p) => p.task === 4)?.text).toContain('.mekk/designs/grey-button/list.v1');
  expect(readFileSync(path.join(repo, '.mekk/builds/grey-button/build.tasks/3.md'), 'utf8')).toContain(
    'Feature: Help page. It says how.',
  );
});

test('a screen goes back by itself after the review and by you after the end, with a task set aside', async () => {
  acts[1] = [(a) => a.doTask('1.txt')];
  acts[2] = [asks];
  acts[3] = [(a) => a.doTask('3.txt')];
  acts[4] = [waits, (a) => a.doTask('4.txt')];
  stepActs.review = [(a, text) => a.handIn(text, { bugs: ['The button is wider'] })];
  stepActs.recap = [
    (a, text) =>
      a.handIn(text, {
        parts: [{ id: 'button', now: 'The button is grey.', try: 'Open any order.' }],
        left: [{ task: 2, title: 'Say which colour', detail: 'Then the email is sent.' }],
        unchecked: ['A real order'],
      }),
  ];
  await drawnPlan('true');
  await taskIs(2, 'blocked');
  // The first feature was checked, reviewed, fixed and reviewed again before the next one began.
  const fix = prompts.filter((p) => p.text.includes('The button is wider'));
  expect(fix.map((p) => p.step ?? 'fix')).toEqual(['fix', 'review']);
  expect(fix[0].session).toBe(prompts.find((p) => p.task === 1)?.session ?? '');
  const during = await view();
  expect(during.result).toBeUndefined();
  expect(during.screens).toMatchObject([
    {
      id: 'order',
      part: 'button',
      tasks: [1],
      drawing: { version: 1, file: 'order.v1.html' },
      real: { pictures: [{ theme: 'light', file: 'order.filled.light.png' }, { theme: 'dark' }] },
    },
  ]);
  const file = (name: string) =>
    request(`${q('/file')}&name=${name}`).then((res) => [res.status, res.headers.get('content-type')]);
  expect(await file('order.filled.light.png')).toEqual([200, 'image/png']);
  expect(await file('order.v1.html')).toEqual([200, 'text/html; charset=utf-8']);
  expect((await file('other.filled.light.png'))[0]).toBe(404);

  expect(await act({ op: 'set_aside', task: 2 })).toBe('ok');
  await state('done');
  expect(readFileSync(path.join(repo, '.mekk/builds/grey-button/build.md'), 'utf8')).toMatch(
    /- \[~\] The email \(waits for an answer: Which colour\?\)/,
  );
  const v = await view();
  expect(v.steps.map((s) => [s.kind, s.feature, s.state])).toEqual([
    ['check', 'button', 'done'],
    ['review', 'button', 'done'],
    ['check', 'button', 'done'],
    ['review', 'button', 'done'],
    ['recap', undefined, 'done'],
  ]);
  expect(v.result).toEqual({
    parts: [
      { id: 'button', name: 'Refund button', state: 'done', now: 'The button is grey.', try: 'Open any order.' },
      { id: 'mail', name: 'The email', state: 'aside' },
    ],
    found: [],
    left: [{ task: 2, title: 'Say which colour', detail: 'Then the email is sent.' }],
    check: { result: 'passed', command: 'true' },
    unchecked: ['A real order'],
    findings: [],
  });
  expect(v.screens[0]).toMatchObject({ compared: { differences: [] } });
  expect(lines().at(-1)).toBe('Grey button: the build ended, 2 of 3 tasks done. Left for you: Say which colour');

  const sent = { op: 'send_back', screen: 'order', text: 'Also\n- [ ] taller' } as const;
  expect(await act({ op: 'good', screen: 'nope' })).toBe('409 The build has no such screen');
  expect(await act(sent)).toBe('ok');
  expect(await act(sent)).toBe('409 Order page is being built again already');
  await until(() => expect(prompts.some((p) => p.task === 4)).toBe(true));
  const again = await view();
  expect(again.result).toBeUndefined();
  expect(again.parts[0].tasks).toEqual([1, 3, 4]);
  expect(again.screens[0]).toMatchObject({ back: { text: 'Also\n- [ ] taller', task: 4 } });
  expect(prompts.find((p) => p.task === 4)?.text).toContain('Also - [ ] taller');
  const before = again.screens[0].real?.at ?? 0;
  await act({ op: 'message', task: 4, text: 'Go on' });
  await state('done');
  const last = await view();
  expect(last.screens[0].real?.at).toBeGreaterThan(before);
  expect(last.screens[0]).toMatchObject({ compared: { differences: [] } });
  expect(last.screens[0].back).toBeUndefined();
  expect(last.steps.slice(5).map((s) => s.kind)).toEqual(['check', 'review', 'recap']);
  expect(await act({ op: 'good', screen: 'order' })).toBe('ok');
  expect((await view()).screens[0]).toMatchObject({ accepted: true });
  expect((await view()).state).toBe('done');
});

test('a question goes to the chat, the needs list and the phone, and is answered once', async () => {
  spec(['One']);
  acts[1] = [asks, waits];
  say(`/build ${SPEC}`);
  await taskIs(1, 'blocked');
  expect(lines()).toContain('demo: task 1 needs you. Which colour?');
  expect(runs.activeFor(chat.id)).toMatchObject({
    state: 'paused',
    why: 'Needs you: a task is blocked',
    needsYou: true,
  });
  const needs = () => (pushed.mock.calls as unknown as Push[]).filter((c) => c[5].kind === 'needs');
  await until(() => expect(needs()).toHaveLength(1));
  const [title, , text, , , extra] = needs()[0];
  expect([title, text]).toEqual(['Build needs you in shop', 'Task 1: Which colour?']);
  expect(extra).toMatchObject({
    kind: 'needs',
    run: runs.activeFor(chat.id)?.id,
    question: { task: 1, answers: [{ text: 'Red', result: 'It stands out' }, { text: 'Grey' }] },
  });
  // What you write in the chat is for the chat.
  await chat.prompt('How is it going?');
  expect(runs.activeFor(chat.id)?.needsYou).toBe(true);
  expect(await act({ op: 'answer', task: 1, text: 'Red' })).toBe('ok');
  expect(await act({ op: 'answer', task: 1, text: 'Grey' })).toBe('409 Its question is already answered');
  await until(() => expect(prompts.at(-1)).toMatchObject({ task: 1, text: 'Message from the user:\nRed' }));
  expect(runs.activeFor(chat.id)?.needsYou).toBe(false);
});

test('the history, what an agent did, a message, a new agent and an added task', async () => {
  spec(['One', 'Two']);
  acts[1] = [waits, waits];
  say(`/build ${SPEC}`);
  await taskIs(1, 'building');
  const transcript = (more = '') =>
    call<{ events: { kind: string; text: string }[]; error?: string }>('GET', `${q('/task')}&task=1${more}`);
  await until(async () => expect((await transcript()).body.events.at(-1)?.text).toBe('Working'));
  expect(await act({ op: 'start_over', task: 1 })).toBe('ok');
  await until(async () => expect((await view()).tasks[0].tries).toHaveLength(2));
  expect((await view()).tasks[0].tries[0]).toMatchObject({ n: 1, result: 'replaced' });
  expect((await transcript('&try=1')).body.events[0].text).toBe('Saved');
  expect((await call('GET', `${q('/task')}&task=9`)).status).toBe(404);

  expect(await act({ op: 'add', text: 'Three', files: ['c.ts'] })).toBe('ok');
  expect(await act({ op: 'add', text: 'Four' })).toBe('ok');
  expect(await tool('build', { do: 'state' })).toContain('Task 4 (waiting): Four');
  // Typed in the task's own session, as an app that has it open would send it.
  const [session] = tasks.values();
  expect(() => command(session, { type: 'interrupt' })).toThrow('task of a build');
  command(session, { type: 'prompt', text: 'Use blue', id: 'm1' });
  command(session, { type: 'prompt', text: 'Use blue', id: 'm1' });
  await state('done');
  expect(prompts.filter((p) => p.text.includes('Use blue'))).toHaveLength(1);
  const history = (await call<{ did: string }[]>('GET', q('/history'))).body.map((h) => h.did);
  expect(history).toEqual(
    expect.arrayContaining(['Task 1 starts over', 'Passed your message to task 1', 'Added task 3']),
  );
  expect(readFileSync(path.join(repo, SPEC), 'utf8')).toContain('- [x] Three\n  Files: `c.ts`\n- [x] Four');
  expect(await act({ op: 'message', task: 1, text: 'Hi' })).toBe('409 Task 1 is done already');
});

test('a chat runs its builds one at a time, and shows them all', async () => {
  spec(['One']);
  spec(['Two'], '.mekk/specs/other.md');
  acts[1] = [waits];
  say(`/build ${SPEC}`);
  await taskIs(1, 'building');
  say('/build .mekk/specs/other.md');
  await until(() => expect(lines()).toContain('other: starts after the build before it'));
  const v = await view();
  expect(v.builds.map((b) => [b.title, b.state])).toEqual([
    ['demo', 'running'],
    ['other', 'waiting'],
  ]);
  const other = v.builds[1].id;
  expect(await act({ op: 'resume' }, other)).toBe('409 The build before it goes first');
  // The lists show the one that goes on.
  expect(liveList().find((c) => c.id === chat.id)?.run?.id).toBe(v.id);
  expect(await act({ op: 'stop' })).toBe('ok');
  await state('done', other);
  expect((await view(v.id)).state).toBe('stopped');
  expect(await act({ op: 'add', text: 'More' }, 'nope')).toBe('409 This chat has no such build');
});

test('a small change an older build found is removed once nothing works on the branch', async () => {
  spec(['One', 'Fix it'], SPEC, 'Final check: `true`');
  let refused = '';
  stepActs.recap = [
    async (a, text) => {
      refused = await act({ op: 'remove', feature: 'fix-the-label' });
      a.handIn(text);
    },
  ];
  await atStart({
    check: 'true',
    features: [
      { id: 'more', name: '', tasks: [1] },
      { id: 'fix-the-label', name: 'Fix the label', tasks: [2], found: { why: 'A typo' } },
    ],
  });
  await state('done');
  expect(refused).toBe('409 The build is working. Pause it, or remove this once it has ended');
  expect(await act({ op: 'remove', feature: 'more' })).toBe(
    '409 Only a change the build found and made by itself can be removed',
  );
  const dir = chat.tree?.dir ?? '';
  expect(existsSync(path.join(dir, '2.txt'))).toBe(true);
  expect(await act({ op: 'remove', feature: 'fix-the-label' })).toBe('ok');
  expect([existsSync(path.join(dir, '1.txt')), existsSync(path.join(dir, '2.txt'))]).toEqual([true, false]);
  expect(await view()).toMatchObject({ state: 'done', parts: [{}, { notBuilt: { out: true, removed: true } }] });
  expect(await act({ op: 'remove', feature: 'fix-the-label' })).toBe('409 You removed this feature already');
});

test('a running build stops at 95% weekly usage, and takes work again after the reset', async () => {
  const week = (utilization: number, resets_at: string | null = null) =>
    saveSample(chat.driver.account as UsageKey, { rate_limits: { seven_day: { utilization, resets_at } } }, ++sampled);
  let sampled = Date.now();
  spec(['One', 'Two']);
  acts[1] = [
    async (a) => {
      week(96);
      await a.doTask('1.txt');
    },
  ];
  try {
    say(`/build ${SPEC}`);
    await state('done');
    expect((await view()).tasks.map((t) => t.state)).toEqual(['done', 'waiting']);
    expect(lines().at(-1)).toContain('Weekly usage reached 96%');
    expect(await act({ op: 'add', text: 'Three' })).toBe('409 Weekly usage is 96%, so nothing more is built');
    expect(await act({ op: 'build_rest' })).toBe('409 Weekly usage is 96%, so nothing more is built');
    expect(await view()).toMatchObject({ full: {}, tasks: [{}, { notBuilt: { acts: ['set_aside'] } }] });
    // The last sample is from before the reset.
    week(96, new Date(Date.now() - 1000).toISOString());
    expect((await view()).full).toBeUndefined();
    expect(await act({ op: 'build_rest' })).toBe('ok');
    await until(async () => expect((await view()).tasks[1].state).toBe('done'));
    await state('done');
    expect(await act({ op: 'build_rest' })).toBe('409 Nothing is left that can be built');
    expect(await act({ op: 'set_aside', feature: 'more' })).toBe('409 Nothing of this feature is left to build');
    expect(await act({ op: 'set_aside' })).toBe('409 Name a task or a feature');
  } finally {
    saveSample(chat.driver.account as UsageKey, {}, ++sampled);
  }
});

test('a check command nobody approved runs only after your answer', async () => {
  spec(['One'], SPEC, 'Final check: `touch checked`');
  await atStart({});
  await until(async () => expect((await view()).ask?.line).toBe('touch checked'));
  const { ask, check } = await view();
  expect([ask?.needs.answers?.map((a) => a.text), check]).toEqual([['Run it', 'Run no check'], undefined]);
  expect((await view()).questions).toMatchObject([
    { kind: 'check', line: 'touch checked', needs: { command: 'touch checked' } },
  ]);
  expect(await act({ op: 'check', line: 'rm x', run: true })).toBe('409 That question is no longer open');
  expect(await act({ op: 'check', line: 'touch checked', run: false })).toBe('ok');
  await state('done');
  expect(sh(chat.tree?.dir ?? '', 'status', '--porcelain')).toBe('');

  // Typed by you, the spec is approved as it is.
  spec(['One'], '.mekk/specs/mine.md', 'Final check: `true`');
  acts[1] = [(a) => a.doTask('mine.txt')];
  say('/build .mekk/specs/mine.md');
  await until(async () =>
    expect(await view((await view()).builds[1]?.id)).toMatchObject({ state: 'done', check: 'true' }),
  );
});

test("a permission a task's agent asks for is answered in the chat, also after that was closed", async () => {
  spec(['One']);
  const answers: unknown[] = [];
  const signal = new AbortController().signal;
  const ask: Act = async (a) => {
    for (const command of ['npm publish', 'npm login'])
      answers.push((await a.host.canUseTool('Bash', { command }, { signal })).behavior);
    await a.doTask();
  };
  acts[1] = [ask];
  say(`/build ${SPEC}`);
  await until(() => expect(chat.state.pending).toHaveLength(1));
  expect(chat.state.pending[0]).toMatchObject({
    kind: 'permission',
    title: 'Can it run this command?',
    detail: 'Task 1',
  });
  expect((await view()).tasks[0].request).toBe(chat.state.pending[0].id);
  await cmd({ type: 'permission', id: chat.state.pending[0].id, allow: true });
  await until(() => expect(chat.state.pending[0]).toMatchObject({ input: { command: 'npm login' } }));

  const { sessionId } = chat.state.session;
  closeChat(chat);
  chat = await createChat(repo, sessionId ?? '');
  expect(chat.state.pending).toHaveLength(1);
  expect((await view()).state).toBe('running');
  await cmd({ type: 'permission', id: chat.state.pending[0].id, allow: false });
  await state('done');
  expect(answers).toEqual(['allow', 'deny']);
  expect(chat.state.pending).toEqual([]);
  // The line is there again when the chat is loaded.
  closeChat(chat);
  chat = await createChat(repo, sessionId ?? '');
  expect(lines()).toEqual(['demo: the build ended, 1 of 1 tasks done']);
});

test('a permission stands with the other questions while another task goes on, also without approval', async () => {
  spec(['One', 'Two', 'Three']);
  const command = `npm publish ${'--tag next '.repeat(600)}`;
  let allowed = '';
  acts[1] = [
    async (a) => {
      const input = { command, description: 'Publishes the package' };
      allowed = (await a.host.canUseTool('Bash', input, { signal: new AbortController().signal })).behavior;
      await a.doTask('1.txt');
    },
  ];
  acts[2] = [asks];
  say(`/build auto ${SPEC}`);
  await taskIs(3, 'done');
  const v = await view();
  expect([v.state, v.needsYou, v.builds[0].needsYou, allowed]).toEqual(['running', true, true, '']);
  expect(v.questions).toEqual([
    {
      kind: 'request',
      task: 1,
      request: chat.state.pending[0].id,
      needs: {
        text: 'Can it run this command?',
        example: 'Publishes the package',
        command,
        answers: [
          { text: 'Allow', result: 'It runs this once' },
          { text: 'Deny', result: 'The task goes on without it' },
        ],
      },
    },
    { kind: 'task', task: 2, needs: expect.objectContaining({ text: 'Which colour?' }) },
  ]);
  // The chat's agent can read it, and has no way to answer it.
  expect(await tool('build', { do: 'state' })).toContain('Task 1 waits for the user: Can it run this command?');
  expect(await act({ op: 'answer', task: 1, text: 'Allow' })).toBe('409 Its question is already answered');
  await cmd({ type: 'permission', id: chat.state.pending[0].id, allow: true });
  await state('done');
  expect(allowed).toBe('allow');
  expect((await view()).questions).toMatchObject([{ kind: 'task', task: 2 }]);
  expect(await act({ op: 'answer', task: 2, text: 'Red' })).toBe('ok');
  await taskIs(2, 'done');
  await state('done');
  expect((await view()).questions).toEqual([]);
});

test('/build with a request asks the chat for a plan, and without approval that starts by itself', async () => {
  say('/build auto until 23:59 Grey button');
  await until(() =>
    expect(prompts.at(-1)?.text).toBe(
      'Work this out and plan its build. Ask nothing and decide yourself, the build starts by itself: Grey button',
    ),
  );
  acts[1] = [waits];
  expect(await chat.plans.write(smallTask())).toContain('has started by itself');
  await taskIs(1, 'building');
  expect(await view()).toMatchObject({ auto: true, until: expect.any(Number) });
  // A typed request pauses it, and what comes after it is for the chat.
  say('Pause the build. What is left?');
  await state('paused');
  // The chat gets it a moment after the build is paused, before or after the task's agent gets its brief.
  const typed = () => prompts.filter((p) => p.text === 'Pause the build. What is left?');
  await until(() => expect(typed()).toMatchObject([{ task: undefined }]));
});

test('a new chat whose first message starts a build gets a session, and the build knows it', async () => {
  spec(['One']);
  acts[1] = [waits];
  chat = await createChat(repo);
  say(`/build ${SPEC}`);
  await until(() => expect(chat.state.session.sessionId).toBeTruthy());
  await until(async () => expect(allBuilds().at(-1)?.chat).toBe(chat.state.session.sessionId ?? ''));
  await taskIs(1, 'building');
  runnerOf(allBuilds().at(-1)?.id ?? '')?.send({ kind: 'stop' });
});

test('a Codex chat starts the old loop in a chat of its own, as before', async () => {
  vi.spyOn(CodexDriver.prototype, 'start').mockImplementation(() => undefined);
  const send = vi.spyOn(CodexDriver.prototype, 'send').mockImplementation(() => undefined);
  spec(['One']);
  const builds = allBuilds().length;
  const codex = await createChat(repo, undefined, '', false, 'codex');
  say(`/build ${SPEC}`, codex);
  const run = () => runs.list().find((r) => r.kind === 'build' && r.state !== 'done' && !r.engine);
  await until(() => expect(run()).toBeDefined());
  expect(run()?.chatId).not.toBe(codex.id);
  expect(allBuilds()).toHaveLength(builds);
  runs.end(run()?.id, 'test');
  send.mockRestore();
});

test('a build of the old loop that is still open ends on it, over a restart', async () => {
  spec(['One', 'Two', 'Three'], SPEC, 'Final check: skip');
  const builds = allBuilds().length;
  let cut = false;
  const back = Promise.withResolvers<void>();
  const does = (a: Agent, n: number) => {
    const file = path.join(a.cwd, SPEC);
    a.commit(`old-${n}.txt`);
    writeFileSync(file, readFileSync(file, 'utf8').replace('- [ ]', '- [x]'));
    a.ends();
  };
  talk = (a, text) => {
    if (text === '/clear') return a.clear();
    const n = Number(/^Build run, task (\d)/.exec(text)?.[1] ?? 0);
    if (n === 2 && !cut) cut = true;
    else if (n) does(a, n);
    else if (text.startsWith('The agent host restarted')) back.promise.then(() => does(a, 2));
    else a.ends();
  };
  chat.build.start(`/build ${SPEC}`, { auto: false, until: null, spec: SPEC, request: '' });
  await until(() => expect(cut).toBe(true));
  const run = () => runs.list().find((r) => r.kind === 'build' && !r.engine && r.spec === SPEC && r.cwd === repo);
  const { id, cwd = '', chatId = '' } = run() ?? {};
  const sessionId = get(chatId).state.session.sessionId ?? '';

  // The host ends as a killed process does, so no chat is closed.
  live.clear();
  mkdirSync(path.dirname(RESTORE), { recursive: true });
  const stopped = { midTurn: true, tasks: [] };
  const saved = { sessionId, provider: 'claude', runtime: 'claude-sdk', crons: [], stopped };
  writeFileSync(RESTORE, JSON.stringify({ chats: [saved] }));
  cwds.set(sessionId, cwd);
  await restoreChats();
  const again = get(run()?.chatId ?? '');
  expect([again.id === chatId, onEngine(again)]).toEqual([false, false]);
  say('/build helpers 2', again);
  back.resolve();
  expect(lines(again)).toContain("The build's next tasks may use 2 helpers");
  await until(() => expect(run()).toMatchObject({ id, state: 'done', progress: '3 of 3' }));
  expect(allBuilds()).toHaveLength(builds);
  expect(prompts.filter((p) => p.text.startsWith('Build run, task')).map((p) => p.text.slice(0, 21))).toEqual([
    'Build run, task 1 of ',
    'Build run, task 2 of ',
    'Build run, task 3 of ',
  ]);
  // The next one there is on the engine.
  expect(onEngine(again)).toBe(true);
});

test('a plan for the night asks its check, a command and a question first, and then nothing rings', async () => {
  const input = smallTask();
  const [part] = input.parts;
  const reset = 'ssh laptop reset-list';
  const colours = [
    { answer: 'Red', result: 'It stands out' },
    { answer: 'Grey', result: 'It is calm' },
  ];
  const asking = {
    ...part,
    commands: [{ command: reset, why: 'It empties the list on the laptop.' }],
    questions: [{ question: 'Which colour?', answers: colours }],
  };
  const ran: string[] = [];
  const asks = async (a: Agent, command: string) => {
    const { signal } = new AbortController();
    ran.push((await a.host.canUseTool('Bash', { command }, { signal })).behavior);
  };
  acts[1] = [
    async (a) => {
      a.works();
      await asks(a, reset);
      await asks(a, `${reset} --all`);
      await a.doTask('1.txt');
    },
  ];
  await chat.plans.write({ ...input, check: 'true #night', parts: [asking] });
  const url = `/api/build/plan?chat=${chat.id}&slug=${input.slug}`;
  const plan = async () => (await call<BuildPlan>('GET', url)).body;
  const send = async (body: object) => (await call<{ error?: string }>('POST', url, body)).body.error ?? 'ok';
  const { rev, before } = await plan();
  expect(before.map((q) => [q.kind, q.task, q.part, q.needs.command])).toEqual([
    ['check', undefined, undefined, 'true #night'],
    ['command', 1, part.id, reset],
    ['question', 1, part.id, undefined],
  ]);
  const night = { op: 'approve', rev, night: { until: untilIn(2) } };
  expect(await send(night)).toBe(
    'Answer this before the night: May the build run this check command on finished work?',
  );
  expect(await send({ op: 'settle', question: before[1].id, answer: 'Sure' })).toBe(
    'That is not an answer to this question',
  );
  for (const [i, answer] of ['Run it', 'Allow', 'Blue, like the logo'].entries()) {
    expect(await send({ op: 'settle', question: before[i].id, answer })).toBe('ok');
    expect((await plan()).before.map((q) => q.id)).toEqual(before.slice(i + 1).map((q) => q.id));
  }
  pushed.mockClear();
  expect(await send(night)).toBe('ok');

  // The very same command runs, and another one still waits for you, without a sound.
  await until(() => expect(chat.state.pending).toHaveLength(1));
  expect(ran).toEqual(['allow']);
  const brief = prompts.find((p) => p.task === 1)?.text;
  expect(brief).toContain(`Run them exactly as written, each as a call of its own:\n${reset}`);
  expect(brief).toContain('"Which colour?" The user decided: Blue, like the logo');
  const run = runs.activeFor(chat.id) as ChatRun;
  expect(liveList().find((c) => c.id === chat.id)).toMatchObject({ pending: 1, quiet: 1 });
  // The mutes are read before a push goes out.
  await Bun.sleep(20);
  expect(pushed).not.toHaveBeenCalled();
  tellHeld(run, false);
  await until(() => expect(pushed).toHaveBeenCalled());
  expect(pushed.mock.calls.map(([title, , text]) => [title, text])).toEqual([
    ['Claude needs you in shop', expect.stringMatching(/^Can it run this command\? ./)],
  ]);
  await cmd({ type: 'permission', id: chat.state.pending[0].id, allow: false });
  await state('done');
  expect(ran).toEqual(['allow', 'deny']);
  expect((await view()).check).toBe('true #night');
  await Bun.sleep(20);
  expect(pushed).toHaveBeenCalledTimes(1);
});

const untilIn = (hours: number) => new Date(Date.now() + hours * 3_600_000).toTimeString().slice(0, 5);

test('only a Claude chat of yours builds on the engine', () => {
  const on = (provider: string, more: object = {}) =>
    onEngine({ id: 'x', driver: { provider, unattended: false, ...more } } as unknown as AgentSession);
  expect([on('claude'), on('codex'), on('openrouter'), on('claude', { unattended: true })]).toEqual([
    true,
    false,
    false,
    false,
  ]);
});

test('only tasks in Backlog are built, and they move on the Board as they are', async () => {
  const card = (id: string, board: string, text: string) =>
    ({
      id,
      profile: profileOf(repo),
      status: 'card',
      title: `Task ${id}`,
      group_name: 'Shop',
      board,
      text,
    }) as unknown as HubRow;
  const cards = [card('a', 'planned', 'The list is sorted.'), card('b', 'ideas', 'Perhaps a chart.')];
  const rows = vi.spyOn(assistant, 'hubRows').mockImplementation(async () => cards);
  const push = vi.spyOn(assistant, 'hubPush').mockImplementation(async (changes) => {
    for (const c of changes) Object.assign(cards.find((x) => x.id === c.id) ?? {}, c.fields);
  });
  acts[1] = [waits, (a) => a.doTask('1.txt')];
  try {
    const plan = (tasks: string[]) => tool('build', { do: 'plan', tasks, check: 'true' });
    expect(await plan(['a', 'b'])).toContain('"Task b" is not in Backlog');
    expect(await tool('build', { do: 'add', tasks: ['a'] })).toContain('no build of this chat goes on');
    expect(await plan(['a'])).toStartWith('Planned: 1 feature.');
    expect(cards[0].board).toBe('planned');
    const saved = (await call<BuildPlan>('GET', `/api/build/plan?chat=${chat.id}`)).body;
    await call('POST', `/api/build/plan?chat=${chat.id}&slug=${saved.slug}`, { op: 'approve', rev: saved.rev });
    // One of a few lines needs no agent that plans it.
    await taskIs(1, 'building');
    expect(prompts.some((p) => p.step === 'plan')).toBe(false);
    await until(() => expect(cards[0]).toMatchObject({ board: 'building', repo }));
    await act({ op: 'message', task: 1, text: 'Go on' });
    await state('done');
    await until(() => expect(cards.map((c) => c.board as string)).toEqual(['done', 'ideas']));
  } finally {
    rows.mockRestore();
    push.mockRestore();
  }
});

test('a build links its chat to the card of its spec, also when the chat gets its session later', async () => {
  const card = (name: string) => ({ id: name, profile: 'work', status: 'card', spec: `.mekk/specs/${name}.md`, repo });
  const rows = vi.spyOn(assistant, 'hubRows').mockResolvedValue([card('demo'), card('late')] as never);
  const push = vi.spyOn(assistant, 'hubPush').mockResolvedValue(undefined as never);
  const linked = () =>
    (push.mock.calls as unknown as [{ id: string; fields: { chats: string } }[]][]).map(([[r]]) => r);
  spec(['One']);
  spec(['One'], '.mekk/specs/late.md');
  say(`/build ${SPEC}`);
  await until(() => expect(linked()).toMatchObject([{ id: 'demo' }]));
  expect(linked()[0].fields.chats).toContain(chat.state.session.sessionId ?? 'none');
  const late = await createChat(repo);
  say('/build .mekk/specs/late.md', late);
  await until(() => expect(linked()[1]).toMatchObject({ id: 'late' }));
  expect(linked()[1].fields.chats).toContain(late.state.session.sessionId ?? 'none');
  rows.mockRestore();
  push.mockRestore();
});
