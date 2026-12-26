// A whole build on the engine with a scripted Claude (engine/fakeClaude.ts), on a real server in a temp home with a temp
// repo and a Board of its own: the plan from tasks in Backlog, a change to it, Build all, a question, a new server in the
// middle, a bug the review sends back, a screen you send back, the Board and the result. Prints which agents ran, and fails
// when the build did not follow the rules.
//   bun scripts/stub/engineRun.ts
import {
  closeSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  openSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import type { BuildAct, BuildPlan, BuildView, ChatRun, LiveChat, PlanAct } from '../../shared/protocol';
import { git } from './claude';
import { BUG, CARD_TEXT, CARDS, CHANGE, IDEA, LOG, RUN_HOME, type Told } from './engine/fakeClaude';

const ROOT = path.resolve(import.meta.dir, '../..');
const LIMIT_MS = 110_000;
const WAIT_MS = 30_000;

const home = realpathSync(mkdtempSync(path.join(os.tmpdir(), 'mekk-run-')));
const state = path.join(home, '.mekk');
const shop = path.join(home, 'workspace/shop');
const probe = Bun.serve({ port: 0, fetch: () => new Response() });
const port = Number(probe.port);
await probe.stop(true);

// The Board: a hub that only keeps rows.
type Row = {
  table: string;
  id: string;
  profile: string;
  deleted: boolean;
  updated_at: number;
  fields: Record<string, unknown>;
};
const card = (id: string, title: string, text: string): Row => ({
  table: 'items',
  id,
  profile: 'work',
  deleted: false,
  updated_at: 1,
  fields: { status: 'card', board: 'planned', group_name: 'Refunds', title, text },
});
const LONG = CARD_TEXT.replace('gets a button that asks for a refund', 'opens the form');
const board = new Map(
  [
    card(CARDS.button, 'Refund button', CARD_TEXT),
    card(CARDS.form, 'Refund form', LONG),
    card(CARDS.email, 'Refund email', 'The customer gets an email with the amount.'),
  ].map((r) => [r.id, r]),
);
let version = 1;
const hub = Bun.serve({
  port: 0,
  async fetch(req) {
    const { pathname } = new URL(req.url);
    if (pathname === '/sync') {
      const { changes } = (await req.json()) as { changes: Omit<Row, 'deleted'>[] };
      for (const c of changes)
        board.set(c.id, { ...c, deleted: false, fields: { ...board.get(c.id)?.fields, ...c.fields } });
      version++;
    } else if (pathname !== '/changes') return Response.json({ error: 'Not found' }, { status: 404 });
    return Response.json({ version, hasMore: false, changes: [...board.values()] });
  },
});
const columnOf = (id: string) => board.get(id)?.fields.board;

const env = {
  HOME: home,
  [RUN_HOME]: home,
  TMPDIR: os.tmpdir(),
  // Without the Homebrew folders there is no real claude, codex, gh or netbird to find.
  PATH: '/usr/bin:/bin:/usr/sbin:/sbin',
  BUN_OPTIONS: `--preload ${path.join(import.meta.dir, 'engine/fakeClaude.ts')}`,
  PORT: String(port),
  AGENTVIEW_PORT: String(port),
  AGENTVIEW_NO_SELF_UPDATE: '1',
  ASSISTANT_HUB: `http://127.0.0.1:${hub.port}`,
  CLAUDE_CONFIG_DIR: path.join(home, '.claude'),
  GIT_CONFIG_GLOBAL: '/dev/null',
  GIT_AUTHOR_NAME: 'Stub',
  GIT_AUTHOR_EMAIL: 'stub@example.com',
  GIT_COMMITTER_NAME: 'Stub',
  GIT_COMMITTER_EMAIL: 'stub@example.com',
};

let server: Bun.Subprocess | undefined;
let failed = 0;
const say = (text: string) => console.log(text);
function check(ok: boolean, what: string) {
  say(`  ${ok ? 'ok  ' : 'FAIL'} ${what}`);
  if (!ok) failed++;
}

async function until<T>(what: string, get: () => T | Promise<T>): Promise<NonNullable<T>> {
  for (const end = Date.now() + WAIT_MS; Date.now() < end; await Bun.sleep(50)) {
    const got = await get();
    if (got) return got;
  }
  throw new Error(`Waited ${WAIT_MS / 1000} s for ${what}`);
}

const alive = (pid: number) => {
  try {
    return process.kill(pid, 0);
  } catch {
    return false;
  }
};
const hostPid = () => {
  const file = path.join(state, `host-${port}.sock.pid`);
  return existsSync(file) ? Number(readFileSync(file, 'utf8')) : 0;
};

async function api<T = unknown>(route: string, body?: unknown): Promise<T> {
  const res = await fetch(`http://127.0.0.1:${port}${route}`, {
    ...(body !== undefined && { method: 'POST', body: JSON.stringify(body) }),
    signal: AbortSignal.timeout(20_000),
  });
  const got = (await res.json()) as T & { error?: string };
  if (!res.ok) throw new Error(`${route}: ${res.status} ${got?.error}`);
  return got;
}

// What an app that connects is told first.
async function hello() {
  const stop = new AbortController();
  const signal = AbortSignal.any([stop.signal, AbortSignal.timeout(20_000)]);
  const res = await fetch(`http://127.0.0.1:${port}/api/events`, { signal });
  const text = new TextDecoder();
  let left = '';
  let chats: LiveChat[] = [];
  try {
    for await (const chunk of res.body as ReadableStream<Uint8Array>) {
      left += text.decode(chunk, { stream: true });
      const lines = left.split('\n');
      left = lines.pop() ?? '';
      for (const line of lines.filter((l) => l.startsWith('data: '))) {
        const m = JSON.parse(line.slice(6));
        if (m.type === 'live') chats = m.chats;
        if (m.type === 'runs') return { chats, runs: m.runs as ChatRun[] };
      }
    }
    throw new Error('The event stream ended');
  } finally {
    stop.abort();
  }
}

async function start() {
  const log = openSync(path.join(state, 'logs/server.log'), 'a');
  server = Bun.spawn([process.execPath, path.join(ROOT, 'server/src/index.ts'), shop], {
    cwd: path.join(ROOT, 'server'),
    env,
    stdout: log,
    stderr: log,
  });
  closeSync(log);
  const { pid } = server;
  await until('the server', () => {
    if (server?.exitCode != null) throw new Error('The server ended at its start');
    return fetch(`http://127.0.0.1:${port}/api/connect`).catch(() => null);
  });
  const host = await until('the agent host', hostPid);
  await until('its chats', async () => (await hello().catch(() => null))?.chats.length);
  say(`Server ${pid} with agent host ${host} on port ${port}`);
  return [pid, host];
}

// As the menu bar's Quit: the server first, then its host, which saves the chats.
async function stop(pids: number[]) {
  for (const pid of pids) {
    process.kill(pid, 'SIGTERM');
    await until(`process ${pid} to end`, () => !alive(pid));
  }
  say(`Server ${pids[0]} and agent host ${pids[1]} ended`);
}

function repo(cwd: string) {
  mkdirSync(path.join(cwd, '.mekk/specs'), { recursive: true });
  writeFileSync(path.join(cwd, '.gitignore'), '.mekk\n');
  git(cwd, 'init', '-q', '-b', 'main');
  git(cwd, 'add', '-A');
  git(cwd, 'commit', '-qm', 'Start');
}

const told = () =>
  (existsSync(path.join(home, LOG)) ? readFileSync(path.join(home, LOG), 'utf8') : '')
    .split('\n')
    .filter(Boolean)
    .map((l) => JSON.parse(l) as Told);

async function chatIn(cwd: string, text: string, first: string) {
  await api('/api/cmd', { type: 'new_session', cwd, text, id: crypto.randomUUID() });
  return until(`the session of the chat in ${path.basename(cwd)}`, async () => {
    const mine = (await hello()).chats.filter((c) => c.cwd === cwd && c.sessionId);
    return mine.find((c) => told().some((t) => t.session === c.sessionId && t.text === first))?.sessionId;
  });
}
const chatOf = async (session: string) =>
  (await until('the chat', async () => (await hello()).chats.find((c) => c.sessionId === session))).id;

async function planned(session: string) {
  const plan = async () => {
    const got = await api<BuildPlan | null>(`/api/build/plan?chat=${await chatOf(session)}`);
    return got?.slug ? got : null;
  };
  const first = await until('the plan', plan);
  const act = async (a: PlanAct) => api(`/api/build/plan?chat=${await chatOf(session)}&slug=${first.slug}`, a);
  say('\nPlan');
  check(first.parts.length === 3 && first.tasks === 1, `${first.parts.length} features, one of them small`);
  await act({ op: 'change', part: first.parts[0].id, text: CHANGE });
  const changed = await until('the changed plan', async () => {
    const now = await plan();
    return now?.parts[0].spec?.includes(CHANGE) && !now.waits && now;
  });
  check(changed.rev !== first.rev, 'the change is in the plan, by way of the Board');
  const stale = await act({ op: 'approve', rev: first.rev }).catch(String);
  check(String(stale).includes('has changed'), 'Build all on the plan from before it is refused');
  check(columnOf(CARDS.button) === 'planned', 'its tasks are still in Backlog');
  await act({ op: 'approve', rev: changed.rev });
}

const viewOf = async (session: string) => api<BuildView>(`/api/build/run?chat=${await chatOf(session)}`);
const act = async (session: string, a: BuildAct) => api(`/api/build/run?chat=${await chatOf(session)}`, a);

async function toTheRestart(session: string) {
  const [asks, asked] = await until('the question', async () => {
    const v = await viewOf(session);
    const t = v.tasks.find((x) => x.needs);
    return t && ([t, v] as const);
  });
  say('\nBuild');
  check(asked.needsYou && asks.needs?.answers?.length === 2, 'the Builder of the button asks a question');
  check(asks.subtasks?.length === 2, 'its two tasks are in the build');
  await until('the tasks to move', () => Object.values(CARDS).every((id) => columnOf(id) === 'building'));
  check(true, 'the tasks on the Board are In progress');
  await act(session, { op: 'answer', task: asks.n, text: '14 days' });
  await until('the answer to arrive', () => told().some((t) => t.text === 'Message from the user:\n14 days'));
  return viewOf(session);
}

async function toTheEnd(session: string, before: BuildView) {
  const ended = await until('the end of the build', async () => {
    const v = await viewOf(session);
    return v.state === 'done' && v;
  });
  const asked = before.running[0];
  check(
    ended.id === before.id && ended.tasks[asked - 1].tries.length === 1,
    'the same agent went on after the restart',
  );
  check(ended.done === 4 && ended.total === 4, `${ended.done} of ${ended.total} done, one of them the bug`);
  check(ended.tasks[3].text.includes(BUG.slice(0, 20)), 'the review sent the bug back by itself');
  check(ended.screens.length === 1 && ended.screens.every((s) => s.real), 'the sketched screen has its real picture');
  const runs = { button: [1, 2], form: [1, 1], email: [0, 1] };
  for (const [i, [plans, rounds]] of Object.values(runs).entries()) {
    const { id, name } = ended.parts[i];
    const count = (kind: string) => ended.steps.filter((s) => s.feature === id && s.kind === kind).length;
    check(count('plan') === plans, `${name}: designed ${plans} times`);
    check(count('check') === rounds && count('review') === rounds, `${name}: ${rounds} check and ${rounds} review`);
  }
  await until('the tasks to be done', () => Object.values(CARDS).every((id) => columnOf(id) === 'done'));
  check(true, 'the tasks on the Board are Done');
  const idea = [...board.values()].find((r) => r.fields.title === IDEA);
  check(idea?.fields.board === 'ideas', 'what the review found besides is in Unrefined backlog');

  await act(session, { op: 'send_back', screen: 'order', text: 'Make it smaller' });
  const again = await until('the end after the screen went back', async () => {
    const v = await viewOf(session);
    return v.state === 'done' && v.total === 5 && v;
  });
  check(again.done === 5, 'the screen that went back is built again');
  return again;
}

async function result(session: string, v: BuildView, base: string) {
  say('\nResult');
  const { parts = [], check: ran, left, unchecked } = v.result ?? {};
  for (const p of parts) say(`  ${p.name}: ${p.now}`);
  check(parts.length === 3 && parts.every((p) => p.state === 'done'), 'every part is done');
  for (const text of unchecked ?? []) say(`  Not checked: ${text}`);
  check(
    ran?.result === 'passed' && left?.length === 0 && unchecked?.length === 1,
    'the check passed and nothing is left',
  );
  check(v.base === base, 'Review changes starts where the build did');
  const chat = await until('the chat', async () => (await hello()).chats.find((c) => c.sessionId === session));
  const dir = chat.workDir ?? shop;
  const files = git(dir, 'ls-tree', '-r', '--name-only', 'HEAD')
    .split('\n')
    .filter((f) => f.startsWith('src/'));
  // Two for each designed feature, one for the small one, the polish of the review and two fixes.
  check(files.length === 8 && !git(dir, 'status', '--porcelain'), `${files.length} files are on the chat's branch`);
  const trees = await until('the worktrees of the tasks to go', () => {
    const now = git(shop, 'worktree', 'list').split('\n');
    return !now.some((t) => t.includes('-task-')) && now;
  });
  check(trees.length <= 2, 'no worktree of a task is left');
  const mine = told().filter((t) => t.session === session);
  check(mine.length === 2, 'the chat only got what you said: the request and the change');
}

const ROLES = {
  'Get the feature': 'Designer',
  'Build the feature': 'Builder',
  'Review the finished': 'Reviewer',
  'A review of the feature': 'Reviewer again',
  'A build is over': 'Recap',
};

function agents() {
  say('\nAgents');
  const all = told();
  const by: Record<string, number> = {};
  for (const session of new Set(all.map((t) => t.session))) {
    const mine = all.filter((t) => t.session === session);
    const role = Object.entries(ROLES).find(([start]) => mine[0].text.startsWith(start))?.[1] ?? 'chat';
    by[role] = (by[role] ?? 0) + 1;
    say(
      `  ${role} ${session.slice(0, 8)}: ${mine.map((t) => `"${t.text.split('\n')[0].slice(0, 44)}"`).join(', then ')}`,
    );
  }
  check(by.Designer === 2, 'one Designer for each feature that is not small');
  check(by.Builder === 3, 'one Builder for each feature, its fixes too');
  const logs = ['host.log', 'server.log'].map((f) => readFileSync(path.join(state, 'logs', f), 'utf8')).join('');
  const errors = [...logs.matchAll(/^.*(?:un(?:handled|caught)|\[build\] could not).*$/gm)].map(([line]) => line);
  for (const line of errors) say(`  ${line}`);
  check(!errors.length, 'the logs hold no error of the build');
  const trouble = all.filter((t) => t.trouble);
  for (const t of trouble) say(`  ${t.trouble}`);
  check(!trouble.length, 'no agent met something it did not expect');
}

async function run() {
  for (const dir of [path.join(state, 'logs'), path.join(home, '.claude')]) mkdirSync(dir, { recursive: true });
  const login = JSON.stringify({ oauthAccount: {}, hasCompletedOnboarding: true });
  for (const file of ['.claude.json', '.claude/.claude.json']) writeFileSync(path.join(home, file), login);
  repo(shop);

  writeFileSync(path.join(state, 'settings.json'), JSON.stringify({ roots: ['~/workspace'], ask: { port: 0 } }));
  const pids = await start();
  const session = await chatIn(
    shop,
    '/build Refunds',
    'Work this out with me, then plan its build. I start it with Build all: Refunds',
  );
  await planned(session);
  const before = await toTheRestart(session);
  await stop(pids);
  await start();
  const last = await toTheEnd(session, before);
  await result(session, last, git(shop, 'rev-parse', 'main'));
  agents();
}

function cleanUp() {
  void hub.stop(true);
  for (const pid of [server?.pid, hostPid()]) if (pid && alive(pid)) process.kill(pid, 'SIGKILL');
  if (process.argv.includes('--keep')) say(`Kept ${home}`);
  else rmSync(home, { recursive: true, force: true });
}
for (const sig of ['SIGINT', 'SIGTERM'] as const)
  process.on(sig, () => {
    cleanUp();
    process.exit(1);
  });
const timer = setTimeout(() => {
  say(`FAIL took longer than ${LIMIT_MS / 1000} s`);
  cleanUp();
  process.exit(1);
}, LIMIT_MS);

try {
  await run();
} catch (err) {
  check(false, String(err));
}
clearTimeout(timer);
cleanUp();
say(failed ? `\n${failed} failed` : '\nAll as it should be');
process.exit(failed ? 1 : 0);
