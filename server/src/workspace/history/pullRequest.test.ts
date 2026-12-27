import { afterAll, beforeEach, describe, expect, it, vi } from 'bun:test';
import type { GitNext, GitPush, OpenedPull, PullText } from '../../../../shared/protocol.js';
import { waitFor } from '../../../../testing.js';

type Pull = { number: number; state: string; baseRefName: string; headRefOid: string; isCrossRepository: boolean };
let pulls: Pull[] = [];
let asked: string[][] = [];
// What `gh` prints when it refuses, by its second word.
let refuses: Record<string, string> = {};
let create: () => string = () => '';
let answer: () => Promise<string> = async () => '';
let prompts: string[] = [];

const refuse = (stderr: string) => Object.assign(new Error('failed'), { code: 1, stdout: '', stderr });
const realExec = { ...(await import('../../../../shared/node/exec.js')) };
const realQuick = { ...(await import('../../agent/quickAnswer.js')) };
// Bun keeps a module mock for every later test file, so the real modules go back after this one.
afterAll(() => {
  vi.mock('../../../../shared/node/exec.js', () => realExec);
  vi.mock('../../agent/quickAnswer.js', () => realQuick);
});
vi.mock('../../../../shared/node/exec.js', () => ({
  ...realExec,
  exec: async (cmd: string, args: string[], opts: object) => {
    if (cmd !== 'gh') return realExec.exec(cmd, args, opts);
    asked.push(args);
    if (refuses[args[1]]) throw refuse(refuses[args[1]]);
    return { stdout: args[1] === 'create' ? create() : JSON.stringify(pulls), stderr: '' };
  },
}));
vi.mock('../../agent/quickAnswer.js', () => ({
  quickAnswer: (prompt: string) => {
    prompts.push(prompt);
    return answer();
  },
}));

const { githubLogin, pullOfBranch } = await import('../../integrations/github.js');
const { whyRefused } = await import('./pullRequest.js');
const { post, remoteSetup, route, write } = await import('./testRepo.js');

const pull = (number: number, state: string, headRefOid = 'old', isCrossRepository = false): Pull => ({
  number,
  state,
  baseRefName: 'main',
  headRefOid,
  isCrossRepository,
});
const LOGIN = 'To get started with GitHub CLI, please run:  gh auth login';

beforeEach(() => {
  pulls = [];
  asked = [];
  refuses = {};
  prompts = [];
  create = () => 'https://github.com/o/bike-shop/pull/12\n';
  answer = async () => 'Open the shop on Saturdays\n\nCustomers can book on Saturdays.';
});

function branch() {
  const { me, bare } = remoteSetup();
  me.sh(['config', `url.${bare.dir}.insteadOf`, 'https://github.com/o/bike-shop.git']);
  me.sh(['remote', 'set-url', 'origin', 'https://github.com/o/bike-shop.git']);
  me.sh(['remote', 'set-head', 'origin', 'main']);
  me.sh(['checkout', '-q', '-b', 'saturdays']);
  const commit = (file: string) => {
    write(me.dir, file, 'x\n');
    me.sh(['add', '.']);
    me.sh(['commit', '-q', '-m', `Change ${file}`]);
  };
  const next = async () => (await route<GitNext>(me.dir, 'next')).push;
  const push = async () => {
    await post<{ push: GitPush }>(me.dir, 'push', { start: true });
    return waitFor(
      async () => {
        const now = await next();
        if (now?.state === 'running') throw new Error('still running');
        return now;
      },
      { timeout: 10_000 },
    );
  };
  const open = (title = 'Mine') => post<OpenedPull>(me.dir, 'open-pull', { title, body: 'Text' });
  commit('b.txt');
  return { me, commit, next, push, open, head: () => me.sh(['rev-parse', 'HEAD']) };
}
const creates = () => asked.filter((a) => a[1] === 'create');

describe('the pull request of a branch', () => {
  const cases: [string, Pull[], number | undefined][] = [
    ['an open one', [pull(3, 'OPEN')], 3],
    ['an open one before a merged one', [pull(5, 'MERGED', 'head'), pull(3, 'OPEN')], 3],
    ['one merged at this commit', [pull(5, 'MERGED', 'head')], 5],
    ['one merged before newer commits', [pull(5, 'MERGED')], undefined],
    ['a closed one', [pull(4, 'CLOSED', 'head')], undefined],
    ['one of a fork', [pull(6, 'OPEN', 'head', true)], undefined],
  ];
  it.each(cases)('%s', async (_, there, number) => {
    pulls = there;
    expect((await pullOfBranch('/none', 'b', 'head'))?.number).toBe(number);
  });
});

describe('after a push', () => {
  it('offers a pull request once, and the open one after the next push', async () => {
    const r = branch();
    expect(await r.push()).toMatchObject({ state: 'done', leads: 'open-pr', base: 'main' });
    expect(await r.open()).toEqual({ state: 'open', pr: 12 });
    pulls = [pull(12, 'OPEN')];
    expect(await r.next()).toMatchObject({ leads: 'pr', pr: 12 });
    r.commit('c.txt');
    expect(await r.push()).toMatchObject({ leads: 'pr', pr: 12 });
    expect(await r.open()).toEqual({ state: 'open', pr: 12 });
    expect(creates()).toHaveLength(1);
  });

  it('goes on after a merge, and asks GitHub nothing on main', async () => {
    const r = branch();
    pulls = [pull(12, 'MERGED', r.head())];
    expect(await r.push()).toMatchObject({ leads: 'chat', pr: 12, merged: true, base: 'main' });
    asked = [];
    r.me.sh(['checkout', '-q', 'main']);
    r.commit('d.txt');
    const onMain = await r.push();
    expect(onMain).toMatchObject({ leads: 'chat', base: 'main' });
    expect(onMain?.merged).toBeUndefined();
    expect(asked).toEqual([]);
  });

  it('asks for a sign-in and looks again right after it', async () => {
    const r = branch();
    refuses = { list: LOGIN };
    expect(await r.push()).toMatchObject({ leads: 'signin' });
    expect(await r.open()).toMatchObject({ state: 'refused', signin: true });
    refuses = {};
    githubLogin.run?.done();
    expect(await r.next()).toMatchObject({ leads: 'open-pr' });
  });

  it('keeps what it knew when GitHub does not answer', async () => {
    const r = branch();
    pulls = [pull(12, 'OPEN')];
    await r.push();
    refuses = { list: 'error connecting to api.github.com' };
    githubLogin.run?.done();
    expect(await r.next()).toMatchObject({ leads: 'pr', pr: 12 });
  });
});

describe('opening it', () => {
  it('takes the one an earlier request opened', async () => {
    const r = branch();
    create = () => {
      pulls = [pull(12, 'OPEN')];
      throw refuse('error connecting to api.github.com');
    };
    expect(await r.open()).toEqual({ state: 'refused', why: 'GitHub does not answer' });
    expect(await r.open()).toEqual({ state: 'open', pr: 12 });
    expect(creates()).toHaveLength(1);
  });

  it('takes one that somebody opened meanwhile', async () => {
    const r = branch();
    create = () => {
      pulls = [pull(12, 'OPEN')];
      throw refuse('a pull request for branch "saturdays" into branch "main" already exists:\nhttps://x/pull/12');
    };
    expect(await r.open()).toEqual({ state: 'open', pr: 12 });
  });

  it('opens none without a title or for merged commits', async () => {
    const r = branch();
    expect(await r.open('  ')).toMatchObject({ state: 'refused' });
    pulls = [pull(12, 'MERGED', r.head())];
    expect(await r.open()).toMatchObject({ state: 'refused' });
    expect(creates()).toEqual([]);
  });

  const G = 'pull request create failed: GraphQL: ';
  const cases = [
    [`${G}must be a collaborator (createPullRequest)`, 'You may not open pull requests in shop'],
    [
      `${G}Resource not accessible by personal access token (createPullRequest)`,
      'You may not open pull requests in shop',
    ],
    [
      `${G}ada does not have the correct permissions to execute \`CreatePullRequest\` (createPullRequest)`,
      'You may not open pull requests in shop',
    ],
    [
      `${G}Head sha can't be blank, Base sha can't be blank, No commits between main and b (createPullRequest)`,
      'main has all of it already',
    ],
    ['error connecting to api.github.com\ncheck your internet connection', 'GitHub does not answer'],
    ['gh pr timed out after 60s', 'GitHub does not answer'],
    [
      `${G}Body is too long (maximum is 65536 characters) (createPullRequest)`,
      'Body is too long (maximum is 65536 characters)',
    ],
  ];
  it.each(cases)('says why: %s', (text, why) => expect(whyRefused(text, 'shop', 'main')).toBe(why));
});

describe('the filled in text', () => {
  it('is written once, from the commits', async () => {
    const r = branch();
    await r.push();
    expect(await route<PullText>(r.me.dir, 'pull-text')).toEqual({
      title: 'Open the shop on Saturdays',
      body: 'Customers can book on Saturdays.',
      branch: 'saturdays',
      base: 'main',
    });
    expect(prompts).toHaveLength(1);
    expect(prompts[0]).toContain('Change b.txt');
  });

  it('is written again for a new branch at the same commit', async () => {
    const r = branch();
    await r.push();
    expect((await route<PullText>(r.me.dir, 'pull-text')).branch).toBe('saturdays');
    r.me.sh(['checkout', '-q', '-b', 'sundays']);
    expect((await route<PullText>(r.me.dir, 'pull-text')).branch).toBe('sundays');
  });

  it('lists the commits when it cannot be written', async () => {
    const r = branch();
    answer = async () => {
      throw new Error('Work is full until 14:00');
    };
    const text = () => route<PullText>(r.me.dir, 'pull-text');
    expect(await text()).toMatchObject({ title: 'Change b.txt', body: '- Change b.txt' });
    r.commit('c.txt');
    expect(await text()).toMatchObject({ title: 'Open on Saturdays', body: '- Change c.txt\n- Change b.txt' });
    answer = async () => '\n';
    expect((await text()).title).toBe('Open on Saturdays');
  });
});
