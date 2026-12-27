import { chmodSync, existsSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'bun:test';
import type { GitNext, GitPush } from '../../../../shared/protocol.js';
import { waitFor } from '../../../../testing.js';
import { startGit } from './next.js';
import { pushState } from './push.js';
import { historyRoute } from './route.js';
import { CHAT, askHost, post, remoteSetup, route, tempDir, type tempRepo, write } from './testRepo.js';

type Repo = ReturnType<typeof tempRepo>;

function commit(r: Repo, file: string, text: string, who?: string) {
  write(r.dir, file, text);
  r.sh(['add', '.']);
  r.sh(['commit', '-q', '-m', `Change ${file}`], who);
}
function hook(r: Repo, script: string) {
  const file = '.git/hooks/pre-push';
  write(r.dir, file, `#!/bin/sh\n${script}\n`);
  chmodSync(path.join(r.dir, file), 0o755);
}
const next = (r: Repo) => route<GitNext>(r.dir, 'next');
const start = (r: Repo, body = {}) => post<{ push: GitPush }>(r.dir, 'push', { start: true, ...body });
const ended = (r: Repo) =>
  waitFor(
    async () => {
      const { push } = await next(r);
      if (push?.state === 'running') throw new Error('still running');
      return push;
    },
    { timeout: 10_000 },
  );
const run = async (r: Repo, body = {}) => {
  await start(r, body);
  return ended(r);
};

describe('what stopped a push', () => {
  const FAILED = "error: failed to push some refs to 'github.com:o/r.git'";
  const rejected = (why: string) => `To github.com:o/r.git\n ! [rejected]        main -> main (${why})\n${FAILED}`;
  const cases: [string, string, string][] = [
    ['others pushed', 'behind', `${rejected('fetch first')}\nhint: Updates were rejected because the remote contains`],
    ['fetched before', 'behind', rejected('non-fast-forward')],
    [
      'a protected branch',
      'refused',
      `remote: error: GH006: Protected branch update failed for refs/heads/main.\nTo github.com:o/r.git\n ! [remote rejected] main -> main (protected branch hook declined)\n${FAILED}`,
    ],
    ['a failed check', 'check', `1 failed, 47 passed\n${FAILED}`],
    ['a check about a push', 'check', `${rejected('fetch first')}\n1 failed\n${FAILED}`],
    ['a check that timed out', 'check', `ssh: connect to host x port 22: Operation timed out\n1 failed\n${FAILED}`],
    [
      'no network over ssh',
      'offline',
      'ssh: Could not resolve hostname github.com: nodename nor servname provided, or not known\nfatal: Could not read from remote repository.',
    ],
    [
      'no network over https',
      'offline',
      "fatal: unable to access 'https://github.com/o/r.git/': Could not resolve host: github.com",
    ],
    [
      'GitHub is down',
      'offline',
      "fatal: unable to access 'https://github.com/o/r.git/': The requested URL returned error: 503",
    ],
    [
      'the line dropped during the checks',
      'offline',
      `Connection to github.com closed by remote host.\nfatal: the remote end hung up unexpectedly\n${FAILED}`,
    ],
    [
      'no key',
      'signin',
      'git@github.com: Permission denied (publickey).\nfatal: Could not read from remote repository.',
    ],
    ['no login', 'signin', "fatal: could not read Username for 'https://github.com': terminal prompts disabled"],
    ['no such repository', 'refused', 'ERROR: Repository not found.\nfatal: Could not read from remote repository.'],
    [
      'no right to push',
      'refused',
      "fatal: unable to access 'https://github.com/o/r.git/': The requested URL returned error: 403",
    ],
  ];
  for (const [name, state, text] of cases) it(name, () => expect<string>(pushState(text)).toBe(state));
});

describe('a push the server runs', () => {
  it('sends a branch that was never pushed', async () => {
    const { me, bare } = remoteSetup();
    me.sh(['checkout', '-q', '-b', 'saturdays']);
    commit(me, 'b.txt', 'b\n');
    commit(me, 'c.txt', 'c\n', 'Grace Hopper <g@x>');
    const before = await next(me);
    expect(before).toMatchObject({ git: true, remote: true, unpushed: 2 });
    expect(before.commits.map((c) => [c.subject, c.author, c.files])).toEqual([
      ['Change c.txt', 'Grace Hopper', 1],
      ['Change b.txt', 't', 1],
    ]);
    expect(await run(me)).toMatchObject({ state: 'done', commits: 2, branch: 'saturdays' });
    expect((await next(me)).unpushed).toBe(0);
    expect(bare.sh(['rev-parse', 'saturdays'])).toBe(me.sh(['rev-parse', 'HEAD']));
    commit(me, 'd.txt', 'd\n');
    expect((await next(me)).push).toBeUndefined();
  });

  it('shows what a failed check printed, until the next commit', async () => {
    const { me } = remoteSetup();
    commit(me, 'b.txt', 'b\n');
    hook(me, 'echo "Saturday has 8 times"; echo "1 failed" >&2; exit 1');
    const failed = await run(me);
    expect(failed).toMatchObject({ state: 'check', commits: 1 });
    expect(failed?.tail?.split('\n').sort()).toEqual(['1 failed', 'Saturday has 8 times']);
    commit(me, 'c.txt', 'c\n');
    expect(await next(me)).toMatchObject({ unpushed: 2 });
    expect((await next(me)).push).toBeUndefined();
  });

  it('says the last line while it runs, joins a second start and stops', async () => {
    const { me, bare } = remoteSetup();
    commit(me, 'b.txt', 'b\n');
    hook(me, 'echo "first passed"; exec sleep 60');
    const { push } = await start(me);
    await waitFor(async () => expect((await next(me)).push?.line).toBe('first passed'), { timeout: 5000 });
    expect((await start(me)).push.id).toBe(push.id);
    await historyRoute(me.dir, 'output/stop', new URLSearchParams({ id: String(push.id) }), {}, CHAT, askHost);
    expect(await ended(me)).toMatchObject({ state: 'stopped' });
    expect(bare.sh(['rev-parse', 'main'])).not.toBe(me.sh(['rev-parse', 'HEAD']));
  });

  it('names who pushed first, and pulls before it pushes', async () => {
    const { me, other, bare } = remoteSetup();
    commit(other, 'b.txt', 'b\n', 'Grace Hopper <g@x>');
    commit(other, 'c.txt', 'c\n', 'Grace Hopper <g@x>');
    other.sh(['push', '-q']);
    commit(me, 'd.txt', 'd\n');
    write(me.dir, 'a.txt', 'not committed\n');
    expect(await run(me)).toMatchObject({ state: 'behind', by: 'Grace', theirs: 2 });
    me.sh(['config', 'user.name', 'me']);
    me.sh(['config', 'user.email', 'me@x']);
    expect(await run(me, { pull: true })).toMatchObject({ state: 'done' });
    expect(bare.sh(['rev-parse', 'main'])).toBe(me.sh(['rev-parse', 'HEAD']));
    expect(me.sh(['status', '--porcelain'])).toBe('M a.txt');
  });

  it('pushes nothing when that pull stops on a conflict', async () => {
    const { me, other, bare } = remoteSetup();
    commit(other, 'a.txt', 'theirs\n', 'Grace Hopper <g@x>');
    commit(other, 'b.txt', 'b\n', 'Linus <l@x>');
    other.sh(['push', '-q']);
    commit(me, 'a.txt', 'mine\n');
    const theirs = bare.sh(['rev-parse', 'main']);
    const stopped = await run(me, { pull: true });
    expect(stopped).toMatchObject({ state: 'conflict', theirs: 2 });
    expect(stopped?.by).toBeUndefined();
    expect((await next(me)).operation).toBe('merge');
    expect(bare.sh(['rev-parse', 'main'])).toBe(theirs);
    await post(me.dir, 'merge-abort', {});
    expect((await next(me)).push).toBeUndefined();
  });

  it('keeps the commits when the remote is not there', async () => {
    const { me } = remoteSetup();
    commit(me, 'b.txt', 'b\n');
    me.sh(['remote', 'set-url', 'origin', 'https://127.0.0.1:1/r.git']);
    expect(await run(me)).toMatchObject({ state: 'offline', commits: 1 });
    expect((await next(me)).unpushed).toBe(1);
  });
});

it('starts git in a folder, without the files that hold secrets', async () => {
  const dir = tempDir();
  expect(await route<GitNext>(dir, 'next')).toEqual({ git: false, remote: false, unpushed: 0, commits: [] });
  await expect(startGit(dir, dir)).rejects.toThrow('home folder');
  await post(dir, 'init', {});
  expect(existsSync(path.join(dir, '.gitignore'))).toBe(true);
  expect(await route<GitNext>(dir, 'next')).toMatchObject({ git: true, remote: false, unpushed: 0 });
  await expect(post(dir, 'init', {})).rejects.toThrow('in git already');
  const own = tempDir();
  write(own, '.gitignore', 'mine\n');
  await post(own, 'init', {});
  expect(await Bun.file(path.join(own, '.gitignore')).text()).toBe('mine\n');
});
