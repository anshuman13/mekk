import { afterEach, beforeEach, expect, test, vi } from 'bun:test';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { waitFor } from '../../../../../testing.js';
import type { AgentHost } from '../../../agent/types.js';
import { AgentSession } from '../../session.js';
import { newBuild } from './engine.js';
import { resultOf } from './result.js';
import { BuildRunner, type EngineBuild, type RunnerDeps } from './runner.js';
import { SessionLost } from './taskAgent.js';
import { Agent, fakeDriver } from './testAgent.js';
import type { Build } from './types.js';

const SPEC = '.mekk/specs/demo.md';
let root: string;
let saved: string;
let runner: BuildRunner;
// Every prompt an agent got: the session it went to and the text.
let prompts: { session: string; text: string }[];
let open: Set<AgentSession>;
let sessions: number;
// What the agent does with a prompt. Without an entry it does its task.
let script: ((a: Agent, text: string) => unknown)[];
let gone: Set<string>;

const git = (...args: string[]) => execFileSync('git', args, { cwd: root, encoding: 'utf8' }).trim();
const file = (name: string) => readFileSync(path.join(root, name), 'utf8');
const onDisk = () => JSON.parse(readFileSync(saved, 'utf8')) as EngineBuild;

const deps: RunnerDeps = {
  write: (b) => writeFileSync(saved, JSON.stringify(b)),
  async open(_b, _task, cwd, link, resume) {
    if (resume && gone.has(resume)) throw new SessionLost('Its saved session is gone');
    const agent = (h: AgentHost) => new Agent(h, resume ?? `s${++sessions}`, cwd);
    const s = new AgentSession(cwd, (h) => fakeDriver(agent(h), given), resume ?? null, link);
    open.add(s);
    return s;
  },
  closed: (s) => void open.delete(s),
};
const given = (a: Agent, text: string) => {
  prompts.push({ session: a.session, text });
  // Taken now: a test can end before the agent acts, and the next test's script is not for it.
  const act = script.shift() ?? ((x: Agent) => x.doTask());
  return () => act(a, text);
};

const start = (tasks = ['One', 'Two', 'Three'], state: Partial<Build> = {}) => {
  writeFileSync(path.join(root, SPEC), `Goal: demo\n\n## Tasks\n\n${tasks.map((t) => `- [ ] ${t}\n`).join('')}`);
  const build = newBuild(
    tasks.map((text) => ({ text, files: [] })),
    1,
  );
  const b: EngineBuild = {
    id: 'b',
    cwd: root,
    home: root,
    chat: 'c',
    title: 'Demo',
    startedAt: 1,
    spec: SPEC,
    provider: 'claude',
    runtime: 'claude-sdk',
    bases: {},
    build: { ...build, ...state },
  };
  runner = new BuildRunner(b, deps);
  runner.send({ kind: 'begin' });
};
// The host process ends and a new one reads the build from disk.
const restart = () => {
  runner.close();
  runner = new BuildRunner(onDisk(), deps);
  runner.send({ kind: 'restart' });
};
// Lets fake time pass in steps of a second, with room for what the timers start.
async function pass(ms: number) {
  for (let left = ms; left > 0; left -= 1000) {
    vi.advanceTimersByTime(Math.min(left, 1000));
    await waitFor(() => undefined);
  }
}
const status = (want: string) =>
  waitFor(() => expect(runner.state.status as string).toBe(want), { timeout: 8000, interval: 5 });
const step = (n: number, want: string) =>
  waitFor(() => expect(runner.state.tasks[n - 1].step as string).toBe(want), { timeout: 8000, interval: 5 });
const briefs = () => prompts.filter((p) => /^Task \d+ of \d+ of a build/.test(p.text)).map((p) => p.text.slice(0, 6));
const whys = () => runner.state.history.map((h) => `${h.did}: ${h.why}`);

beforeEach(() => {
  root = mkdtempSync(path.join(tmpdir(), 'engine-'));
  saved = path.join(root, 'build.json');
  mkdirSync(path.join(root, '.mekk/specs'), { recursive: true });
  writeFileSync(path.join(root, '.gitignore'), '.mekk/\nbuild.json\n');
  git('init', '-q');
  git('config', 'user.email', 'build@example.invalid');
  git('config', 'user.name', 'Build');
  git('config', 'core.hooksPath', '/dev/null');
  git('add', '-A');
  git('commit', '-q', '-m', 'Start');
  prompts = [];
  script = [];
  open = new Set();
  gone = new Set();
  sessions = 0;
});
afterEach(() => {
  runner.close();
  vi.useRealTimers();
  rmSync(root, { recursive: true, force: true });
});

test('three tasks run in turn, each in its own session with one brief', async () => {
  start();
  await status('done');
  expect(prompts.map((p) => p.session)).toEqual(['s1', 's2', 's3']);
  expect(briefs()).toEqual(['Task 1', 'Task 2', 'Task 3']);
  expect(file('.mekk/specs/demo.tasks/2.md')).toContain('# Task 2 of 3');
  expect(file(SPEC)).toContain('- [x] One\n- [x] Two\n- [x] Three');
  const [first] = git('log', '--reverse', '--format=%h').split('\n').slice(1);
  expect(file('.mekk/specs/demo.notes.md')).toContain(
    `## Task 1: One, ${first}\n- Did it in s1\n- Works now: You can see it\n`,
  );
  await waitFor(() => expect(open.size).toBe(0));
});

test('a fix goes on in the session that built it, with a brief of its own', async () => {
  const { tasks } = newBuild(
    ['One', 'Two', 'Fix'].map((text) => ({ text, files: [] })),
    1,
  );
  Object.assign(tasks[2], { fix: true, chat: 1 });
  script.push(
    (a) => a.doTask(),
    (a) => a.doTask(),
    (a) => a.doTask('fix.txt'),
  );
  start(['One', 'Two', 'Fix'], { tasks });
  await status('done');
  expect(prompts.map((p) => p.session)).toEqual(['s1', 's2', 's1']);
  expect(prompts[2].text).toMatch(/^What you built in this chat .* Task 3 of 3 of a build/);
});

test('a turn that ends early gets one short line, not the brief', async () => {
  start();
  script.push((a) => a.ends());
  await status('done');
  expect(briefs()).toEqual(['Task 1', 'Task 2', 'Task 3']);
  expect(prompts[1]).toMatchObject({ session: 's1', text: expect.stringContaining('without calling task_done') });
});

test('task_done without a commit is refused, and takes a reason instead', async () => {
  let answer = '';
  script.push(async (a) => {
    answer = (await a.done()) ?? '';
    await a.doTask();
  });
  start(['One']);
  await status('done');
  expect(answer).toContain('changed nothing');
  expect(runner.state.tasks[0].commits).toHaveLength(1);
});

test('an agent gets its subtasks one at a time, and only its own files are committed', async () => {
  writeFileSync(path.join(root, 'yours.txt'), 'yours');
  const piece = (name: string) => (a: Agent) => {
    a.write(name);
    return a.finish();
  };
  script.push(piece('a.txt'), (a) => a.works(), piece('b.txt'));
  start(['Parent\n  Subtasks:\n  1. **First** Make a.\n  2. **Second** Make b.']);
  await waitFor(() => expect(prompts).toHaveLength(2), { timeout: 8000 });
  expect(runner.state.tasks[0].ticked).toEqual([1]);
  restart();
  await status('done');
  expect(prompts[0].text).toContain('Build only subtask 1, "First", now.');
  expect(prompts[1].text).toContain('Now build subtask 2, "Second".');
  expect(prompts[2].text).toContain('You are at subtask 2, "Second".');
  expect(git('log', '--reverse', '--format=%s').split('\n').slice(1)).toEqual(['First', 'Second']);
  expect(onDisk().proved).toEqual({ 1: git('rev-parse', 'HEAD') });
  expect(git('status', '--porcelain')).toBe('?? yours.txt');
  expect(runner.state.tasks[0]).toMatchObject({ ticked: [1, 2], summary: 'Did it in s1\nDid it in s1' });
});

test('a restart in the middle of a turn resumes the same session', async () => {
  script.push((a) => a.works());
  start();
  await waitFor(() => expect(onDisk().build.tasks[0].tries[0]?.session).toBe('s1'));
  restart();
  await status('done');
  expect(prompts.map((p) => p.session)).toEqual(['s1', 's1', 's2', 's3']);
  expect(prompts[1].text).toStartWith('Mekk restarted.');
  expect(briefs()).toEqual(['Task 1', 'Task 2', 'Task 3']);
});

test('a dropped connection resumes the same session after a wait', async () => {
  vi.useFakeTimers({ now: Date.now() });
  script.push((a) => a.ends({ text: 'API Error', passing: 'connection failed' }));
  start();
  await waitFor(() => expect(runner.state.tasks[0].waitUntil).toBeDefined(), { timeout: 8000 });
  expect(open.size).toBe(0);
  await pass(61_000);
  await status('done');
  expect(prompts.map((p) => p.session)).toEqual(['s1', 's1', 's2', 's3']);
  expect(briefs()).toEqual(['Task 1', 'Task 2', 'Task 3']);
  expect(whys()).toContain('Resumed task 1: Its agent or connection was lost');
});

test('a session the provider cannot resume gives a new try, and the history says so', async () => {
  script.push((a) => a.works());
  start();
  await waitFor(() => expect(onDisk().build.tasks[0].tries[0]?.session).toBe('s1'));
  gone.add('s1');
  restart();
  await status('done');
  expect(briefs()).toEqual(['Task 1', 'Task 1', 'Task 2', 'Task 3']);
  expect(whys()).toContain('Task 1 lost its session: Its saved session is gone');
  expect(whys()).toContain('Started task 1: Its last session could not be resumed');
});

test('a question waits, and its answer goes to the same agent', async () => {
  script.push((a) => {
    a.blocked();
    a.ends();
  });
  start(['One']);
  await step(1, 'blocked');
  expect(runner.state.tasks[0].needs).toMatchObject({ text: 'Which colour?', answers: [{ text: 'Red' }, {}] });
  runner.send({ kind: 'answer', task: 1, text: '/clear Red' });
  await status('done');
  expect(prompts[1]).toEqual({ session: 's1', text: 'Message from the user:\n/clear Red' });
  expect(runner.state.tasks[0].owed).toEqual([]);
});

// Task 1 gets a message in its turn, and the turn ends before its agent reads it.
async function missed() {
  vi.useFakeTimers({ now: Date.now() });
  let agent: Agent | undefined;
  script.push(
    (a) => {
      agent = a;
      a.works();
    },
    () => undefined,
  );
  start(['One']);
  await waitFor(() => expect(runner.state.tasks[0].tries[0]?.session).toBe('s1'), { timeout: 8000 });
  runner.send({ kind: 'message', task: 1, text: 'Use blue' });
  await waitFor(() => expect(prompts).toHaveLength(2));
  const event = [...open][0].state.events.find((e) => e.kind === 'user' && e.queued);
  agent?.unread.add(event?.id ?? '');
  agent?.ends();
  return { agent: agent as Agent, id: event?.id ?? '' };
}

test('a message the agent had not read when its turn ended gets a turn of its own', async () => {
  const { agent, id } = await missed();
  expect(runner.state.tasks[0]).toMatchObject({ nudged: false, owed: [{ text: 'Use blue' }] });
  agent.unread.delete(id);
  agent.host.turnStarted();
  await agent.doTask();
  await status('done');
  expect(prompts).toHaveLength(2);
});

test('a message no turn starts for goes to the agent again', async () => {
  await missed();
  await pass(9 * 60_000);
  await status('done');
  expect(prompts.map((p) => p.session)).toEqual(['s1', 's1', 's1']);
  expect(prompts[2].text).toContain('Use blue');
});

// A build of one feature with a file of its own.
const FEATURE = '.mekk/builds/demo/sort.md';
const agreed = '# Sort the list\nNewest first.\n';
function feature(text = agreed, state: Partial<Build> = {}, unplanned = false) {
  mkdirSync(path.join(root, path.dirname(FEATURE)), { recursive: true });
  writeFileSync(path.join(root, FEATURE), text);
  const one = { id: 'sort', name: 'Sort the list', spec: FEATURE, tasks: unplanned ? [] : [1] };
  start(unplanned ? [] : (state.tasks?.map((t) => t.text) ?? [one.name]), {
    features: [{ ...one, ...(unplanned && { unplanned }) }],
    ...state,
  });
}
const planned = `${agreed}\n## Tasks\n- [ ] The server sorts. \`list.ts\`.\n- [ ] The button. \`page.ts\`.\n`;
const piece = (name: string) => (a: Agent) => {
  a.write(name);
  return a.finish();
};
const commits = () => git('log', '--reverse', '--format=%s').split('\n').slice(1);

test('a feature is planned when it starts, and one agent builds all its tasks', async () => {
  script.push(
    (a, text) => {
      const early = a.handIn(text);
      expect(early).toContain('has no line such as');
      writeFileSync(path.join(root, FEATURE), planned);
      return a.handIn(text);
    },
    () => undefined,
    piece('list.ts'),
    piece('page.ts'),
  );
  feature(agreed, {}, true);
  await status('done');
  expect(prompts[0].text).toContain('The user agreed on this:\n\n# Sort the list');
  const [built, next] = prompts.filter((p) => p.session === 's2');
  expect(built.text).toStartWith(`Build the feature in ${path.join(root, FEATURE)}.`);
  expect(next.text).toContain('Checked and committed. Now do "The button" in ');
  expect(commits()).toEqual(['The server sorts', 'The button']);
  expect(file(FEATURE).match(/- \[x\]/g)).toHaveLength(2);
});

test('an agent whose chat was shortened goes on with the next task', async () => {
  let keep: string | undefined;
  script.push((a) => {
    keep = a.host.task?.keep();
    a.host.setSession({ compacting: true });
    a.host.setSession({ compacting: false });
    return piece('list.ts')(a);
  }, piece('page.ts'));
  feature(planned);
  await status('done');
  expect(prompts.map((p) => p.session)).toEqual(['s1', 's1']);
  expect(keep).toStartWith(`Keep what the next tasks of ${path.join(root, FEATURE)} need`);
  expect(runner.state.tasks[0].tries.map((t) => t.result as string)).toEqual(['done']);
  expect(commits()).toEqual(['The server sorts', 'The button']);
});

const grouped = `${agreed}
## Tasks
### Server
- [ ] The rule. \`rule.ts\`.
- [ ] The answer. \`list.ts\`.
### Page
After: Server
- [ ] The button. \`page.ts\`.
`;

test('each group of tasks has a builder, and a bug goes back to the one that built its group', async () => {
  let refused = '';
  script.push(
    (a, text) => {
      writeFileSync(path.join(root, FEATURE), grouped.replace('After: Server', 'After: Mail'));
      refused = a.handIn(text);
      writeFileSync(path.join(root, FEATURE), grouped);
      return a.handIn(text);
    },
    () => undefined,
    piece('rule.ts'),
    piece('list.ts'),
    piece('page.ts'),
    (a, text) => a.handIn(text, { bugs: [{ text: 'It sorts backwards', group: 'Server' }] }),
    piece('fix.ts'),
    (a, text) => a.handIn(text),
  );
  feature(agreed, { final: true }, true);
  await status('done');
  expect(refused).toContain('"Page" comes after "Mail"');
  expect(runner.state.tasks.map((t) => [t.group, t.after, t.tries.length])).toEqual([
    ['Server', undefined, 1],
    ['Page', [1], 1],
    [undefined, undefined, 1],
  ]);
  expect(prompts.filter((p) => p.session === 's2').map((p) => p.text.slice(0, 24))).toEqual([
    'Build the group "Server"',
    'Checked and committed. N',
    'The review found these b',
  ]);
  expect(prompts.find((p) => p.session === 's3')?.text).toStartWith('Build the group "Page"');
  expect(commits().slice(0, 3)).toEqual(['The rule', 'The answer', 'The button']);
});

test('a group that starts over goes on after what is ticked', async () => {
  script.push(piece('rule.ts'), () => undefined, piece('list.ts'), piece('page.ts'));
  const all = [
    { text: 'Sort the list: Server', files: [], group: 'Server' },
    { text: 'Sort the list: Page', files: [], group: 'Page', after: [1] },
  ];
  const tasks = newBuild(all, 1).tasks.map((t, i) => ({ ...t, group: all[i].group }));
  feature(grouped, { tasks, features: [{ id: 'sort', name: 'Sort the list', spec: FEATURE, tasks: [1, 2] }] });
  await waitFor(() => expect(prompts).toHaveLength(2), { timeout: 8000 });
  runner.send({ kind: 'start_over', task: 1 });
  await status('done');
  expect(prompts.map((p) => p.session)).toEqual(['s1', 's1', 's2', 's3']);
  expect(file(FEATURE).match(/- \[x\]/g)).toHaveLength(3);
  expect(commits()).toEqual(['The rule', 'The answer', 'The button']);
});

test('the build commits what a review fixed itself, and its recap says so', async () => {
  const found: { title: string; text: string }[] = [];
  deps.toBoard = (_b, _id, items) => void found.push(...items);
  script.push(
    piece('list.ts'),
    (a, text) => {
      a.write('list.ts', 'wider');
      return a.handIn(text, {
        fixed: ['The row was too narrow'],
        board: [{ title: 'Sort by name', text: 'Nobody asked for it.' }],
        undecided: ['Oldest first on the phone?'],
      });
    },
    (a, text) => a.handIn(text),
  );
  feature(agreed, { final: true });
  await status('done');
  delete deps.toBoard;
  expect(commits()).toEqual(['Sort the list', 'Polish Sort the list']);
  expect(git('status', '--porcelain')).toBe('');
  expect(found.map((f) => f.title)).toEqual(['Sort by name']);
  const { fixed, left } = resultOf(onDisk());
  expect(fixed?.join()).toContain('The row was too narrow');
  expect(left.map((l) => l.title).join()).toContain('Oldest first on the phone?');
});

test('a task you add goes in the spec after what someone else wrote there', async () => {
  let go = () => undefined as unknown;
  script.push((a) => {
    go = () => a.doTask();
  });
  start(['One']);
  await waitFor(() => expect(prompts).toHaveLength(1));
  writeFileSync(path.join(root, SPEC), `${file(SPEC)}- [ ] By hand\n`);
  await runner.add('Added\nlater', ['a.ts']);
  expect(runner.state.tasks.map((t) => t.text)).toEqual(['One', 'By hand', 'Added later']);
  go();
  await status('done');
  expect(file(SPEC)).toContain('- [x] One\n- [x] By hand\n- [x] Added later\n  Files: `a.ts`');
});

test('a usage limit ends the agent and resumes it after the reset', async () => {
  vi.useFakeTimers({ now: Date.now() });
  const reset = Date.now() + 5 * 60_000;
  script.push((a) => {
    a.host.limit(reset);
    a.ends({ text: 'limit' });
  });
  start(['One']);
  await waitFor(() => expect(runner.state.hold).toBe(reset + 60_000), { timeout: 8000 });
  await pass(5 * 60_000);
  expect(prompts).toHaveLength(1);
  await pass(61_000);
  await status('done');
  expect(prompts.map((p) => p.session)).toEqual(['s1', 's1']);
});

test('8 minutes without activity stops the agent and resumes it once', async () => {
  vi.useFakeTimers({ now: Date.now() });
  script.push((a) => a.works());
  start(['One']);
  await waitFor(() => expect(runner.state.tasks[0].tries[0]?.session).toBe('s1'), { timeout: 8000 });
  await pass(9 * 60_000);
  await status('done');
  expect(prompts.map((p) => p.session)).toEqual(['s1', 's1']);
  expect(prompts[1].text).toStartWith('You showed no activity');
});

test('output of a background command counts as activity, and a command gone silent is still stopped', async () => {
  vi.useFakeTimers({ now: Date.now() });
  const command = { toolUseId: 'c', tool: 'Bash', description: 'Long tests', shell: true, activeAt: Date.now() };
  script.push((a) => {
    a.works();
    a.running = [command];
    a.ends();
  });
  start(['One']);
  await waitFor(() => expect(runner.state.tasks[0].tries[0]?.session).toBe('s1'), { timeout: 8000 });
  for (let i = 0; i < 4; i++) {
    await pass(5 * 60_000);
    command.activeAt = Date.now();
  }
  expect(prompts).toHaveLength(1);
  await pass(7 * 60_000);
  expect(prompts).toHaveLength(1);
  await pass(2 * 60_000);
  await status('done');
  expect(prompts.map((p) => p.session)).toEqual(['s1', 's1']);
  expect(prompts[1].text).toStartWith('You showed no activity');
});

test("a background helper's work counts as activity", async () => {
  vi.useFakeTimers({ now: Date.now() });
  let agent: Agent | undefined;
  script.push((a) => {
    agent = a;
    a.works();
    a.running = [{ toolUseId: 'h', tool: 'Agent', description: 'Helper' }];
    a.ends();
  });
  start(['One']);
  await waitFor(() => expect(runner.state.tasks[0].tries[0]?.session).toBe('s1'), { timeout: 8000 });
  for (let i = 0; i < 4; i++) {
    await pass(5 * 60_000);
    agent?.host.pushEvent({
      id: `u${i}`,
      kind: 'tool_use',
      name: 'Read',
      input: {},
      summary: '',
      at: Date.now(),
      parent: 'h',
    });
  }
  expect(prompts).toHaveLength(1);
});

test('nothing runs while the state cannot be saved', async () => {
  vi.useFakeTimers({ now: Date.now() });
  const { write } = deps;
  deps.write = () => {
    throw new Error('disk full');
  };
  try {
    start(['One']);
    await pass(1000);
    expect(prompts).toEqual([]);
  } finally {
    deps.write = write;
  }
  await pass(10_000);
  await status('done');
  expect(briefs()).toEqual(['Task 1']);
});

test('no new task starts while Mekk waits to restart', async () => {
  let go = () => undefined as unknown;
  script.push((a) => {
    go = () => a.doTask();
  });
  start();
  await waitFor(() => expect(prompts).toHaveLength(1));
  runner.send({ kind: 'restarting', on: true });
  go();
  await step(1, 'done');
  await Bun.sleep(20);
  expect(prompts).toHaveLength(1);
  runner.send({ kind: 'restarting', on: false });
  await status('done');
  expect(briefs()).toEqual(['Task 1', 'Task 2', 'Task 3']);
});
