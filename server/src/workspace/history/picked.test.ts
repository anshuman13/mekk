import { mkdirSync, renameSync, rmSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'bun:test';
import { gitRoute, gitStatus } from '../git.js';
import { commitMessage } from './commitMessage.js';
import { post, tempDir, tempRepo, write } from './testRepo.js';

const TEN = Array.from({ length: 10 }, (_, i) => `line ${i}`);
const lines = (change: Record<number, string>) => `${TEN.map((l, i) => change[i] ?? l).join('\n')}\n`;

function repo() {
  const r = tempRepo();
  for (const [k, v] of [
    ['user.name', 'me'],
    ['user.email', 'me@x'],
  ])
    r.sh(['config', k, v]);
  return r;
}
function filled() {
  const r = repo();
  for (const f of ['a.txt', 'b.txt', 'old.txt', 'gone.txt']) write(r.dir, f, `${f}\n${lines({})}`);
  r.sh(['add', '.']);
  r.sh(['commit', '-q', '-m', 'init']);
  return r;
}
const commit = (dir: string, body: Record<string, unknown>) =>
  gitRoute(dir, 'commit', new URLSearchParams(), { message: 'Next', ...body });
const held = (r: { sh: (a: string[]) => string }) =>
  r.sh(['show', '--format=', '--name-status', '-M', 'HEAD']).split('\n').sort();

describe('a commit of the ticked files', () => {
  it('holds them and no other, also when another was staged before', async () => {
    const r = filled();
    write(r.dir, 'a.txt', 'changed\n');
    write(r.dir, 'b.txt', 'changed\n');
    write(r.dir, 'new.txt', 'new\n');
    rmSync(path.join(r.dir, 'gone.txt'));
    r.sh(['add', 'b.txt']);
    await commit(r.dir, { files: ['a.txt', 'new.txt', 'gone.txt'] });
    expect(held(r)).toEqual(['A\tnew.txt', 'D\tgone.txt', 'M\ta.txt']);
    expect(r.sh(['status', '--porcelain'])).toBe('M b.txt');
  });

  it('takes both names of a rename that is ticked, and neither when it is not', async () => {
    const r = filled();
    renameSync(path.join(r.dir, 'old.txt'), path.join(r.dir, 'now.txt'));
    r.sh(['add', '-A']);
    write(r.dir, 'a.txt', 'changed\n');
    await commit(r.dir, { files: ['a.txt'] });
    expect(held(r)).toEqual(['M\ta.txt']);
    r.sh(['add', '-A']);
    await commit(r.dir, { files: ['now.txt'] });
    expect(held(r)).toEqual(['R100\told.txt\tnow.txt']);
  });

  it('takes a part as it is staged, and the status counts its changes', async () => {
    const r = filled();
    write(r.dir, 'a.txt', `a.txt\n${lines({ 1: 'one' })}`);
    r.sh(['add', 'a.txt']);
    write(r.dir, 'a.txt', `a.txt\n${lines({ 1: 'one', 8: 'eight' })}`);
    write(r.dir, 'b.txt', 'changed\n');
    expect((await gitStatus(r.dir)).parts).toEqual({ 'a.txt': { in: 1, of: 2 } });
    let asked = '';
    await commitMessage(r.dir, { files: ['b.txt'], parts: ['a.txt'] }, async (p) => {
      asked = p;
      return 'x';
    });
    expect(asked).toContain('+one');
    expect(asked).toContain('+changed');
    expect(asked).not.toContain('+eight');
    await commit(r.dir, { files: [], parts: ['a.txt'] });
    expect(r.sh(['show', 'HEAD:a.txt'])).not.toContain('eight');
    expect(r.sh(['status', '--porcelain'])).toBe('M a.txt\n M b.txt');
  });

  it('leaves files outside the folder as they are staged', async () => {
    const r = filled();
    mkdirSync(path.join(r.dir, 'app'));
    write(r.dir, 'app/c.txt', 'c\n');
    write(r.dir, 'app/d.txt', 'd\n');
    write(r.dir, 'a.txt', 'changed\n');
    r.sh(['add', 'a.txt', 'app/d.txt']);
    await commit(path.join(r.dir, 'app'), { files: ['c.txt'] });
    expect(held(r)).toEqual(['A\tapp/c.txt', 'M\ta.txt']);
  });

  it('makes the first commit, and refuses one without files', async () => {
    const r = repo();
    write(r.dir, 'a.txt', 'a\n');
    write(r.dir, 'b.txt', 'b\n');
    r.sh(['add', 'b.txt']);
    await expect(commit(r.dir, { files: [] })).rejects.toThrow('Choose files');
    let asked = '';
    await commitMessage(r.dir, { files: ['a.txt'] }, async (p) => {
      asked = p;
      return 'x';
    });
    expect(asked).toContain('+a');
    expect(asked).not.toContain('+b');
    await commit(r.dir, { files: ['a.txt'] });
    expect(held(r)).toEqual(['A\ta.txt']);
  });

  it('adds the ticked files to the last commit', async () => {
    const r = filled();
    write(r.dir, 'a.txt', 'changed\n');
    write(r.dir, 'b.txt', 'changed\n');
    r.sh(['add', 'b.txt']);
    await post(r.dir, 'commit', { amend: true, message: 'First', files: ['a.txt'] });
    expect(r.sh(['log', '--format=%s'])).toBe('First');
    expect(r.sh(['status', '--porcelain'])).toBe('M b.txt');
  });
});

it('says that a folder without git has no files', async () => {
  expect(await gitStatus(tempDir())).toEqual({ branch: '', ahead: 0, behind: 0, files: [] });
});
