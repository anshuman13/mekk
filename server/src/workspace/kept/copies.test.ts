import { afterEach, describe, expect, it } from 'bun:test';
import { execFileSync } from 'node:child_process';
import {
  chmodSync,
  existsSync,
  lstatSync,
  mkdirSync,
  readFileSync,
  readlinkSync,
  realpathSync,
  rmSync,
  statSync,
  symlinkSync,
  unlinkSync,
  utimesSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import type { KeptCopy, KeptCopyPage, KeptCopyText, Undone } from '../../../../shared/protocol.js';
import { gitEnv } from '../../../../testing.js';
import { STATE_DIR } from '../../config.js';
import { gitRoute } from '../git.js';
import { post, route, tempDir, tempRepo } from '../history/testRepo.js';
import { undone } from './undone.js';

type Back = { undone?: Undone; changed?: string[] };
const OWNER = '33333333-2222-4333-8444-000000000001';
const FILES = ['a.txt', 'b.txt', 'c.txt'];

afterEach(() => rmSync(path.join(STATE_DIR, 'undone'), { recursive: true, force: true }));

function project() {
  const repo = tempRepo();
  const { dir } = repo;
  const at = (f: string) => path.join(dir, f);
  const write = (f: string, text: string | Buffer) => writeFileSync(at(f), text);
  const read = (f: string) => readFileSync(at(f), 'utf8');
  for (const f of FILES) write(f, `${f}\n`);
  repo.sh(['add', '.']);
  repo.sh(['commit', '-qm', 'init']);
  const list = async (from = dir) => (await route<{ copies: KeptCopy[] }>(from, 'copies')).copies;
  const open = (id: string, from = dir) => route<KeptCopyPage>(from, 'copy', { id });
  const back = (id: string, body: object = {}, from = dir) => post<Back>(from, 'copy-back', { id, ...body });
  const remove = (id: string) => post(dir, 'copy-remove', { id });
  const discard = (body: object) =>
    gitRoute(dir, 'discard', new URLSearchParams(), body as Record<string, unknown>) as Promise<Back>;
  const undo = ({ undone: u }: Back) =>
    gitRoute(dir, 'bring-back', new URLSearchParams(), { id: u?.id ?? '' }) as Promise<Back>;
  return { ...repo, at, write, read, list, open, back, remove, discard, undo };
}
type Project = ReturnType<typeof project>;

// Each way a copy is made: the three files say "mine", and are as in the last commit after it.
const KINDS: Record<string, (p: Project) => Promise<unknown>> = {
  undo: (p) => p.discard({ paths: FILES }),
  chat: async (p) => {
    for (const f of FILES) {
      const done = await undone.keep(OWNER, 'review-1', p.dir, p.at(f));
      p.write(f, `${f}\n`);
      await done(true);
    }
  },
  terminal: async (p) => p.sh(['stash', 'push', '-q', '-m', 'Try the new rounding']),
};

async function kept(kind: string) {
  const p = project();
  for (const f of FILES) p.write(f, `mine ${f}\n`);
  await KINDS[kind](p);
  expect(FILES.map(p.read)).toEqual(FILES.map((f) => `${f}\n`));
  const [copy] = await p.list();
  return { p, copy };
}

describe.each(Object.keys(KINDS))('a copy from %s', (kind) => {
  it('is listed and comes back whole in another process', async () => {
    const { p, copy } = await kept(kind);
    expect(copy).toMatchObject({ kind, files: 3 });
    const run = `import { bringCopyBack } from ${JSON.stringify(path.join(import.meta.dir, 'copies.ts'))};
      import { keptCopy } from ${JSON.stringify(path.join(import.meta.dir, '../../host/kept/keptCopy.ts'))};
      await bringCopyBack(${JSON.stringify(p.dir)}, { id: ${JSON.stringify(copy.id)} }, keptCopy);`;
    execFileSync(process.execPath, ['-e', run], { env: { ...gitEnv(), AGENTVIEW_LIMITS_DIR: STATE_DIR } });
    expect(FILES.map(p.read)).toEqual(FILES.map((f) => `mine ${f}\n`));
    expect(p.sh(['diff', '--cached', '--name-only'])).toBe('');
  });

  it('gives one file back and leaves the others and their copy', async () => {
    const { p, copy } = await kept(kind);
    const r = await p.back(copy.id, { paths: ['b.txt'] });
    expect(FILES.map(p.read)).toEqual(['a.txt\n', 'mine b.txt\n', 'c.txt\n']);
    const left = await p.open(copy.id);
    const ready = left.files.filter((f) => f.state === 'ready').map((f) => f.path);
    expect([ready, left.lost]).toEqual([['a.txt', 'c.txt'], 2]);
    // Its text is not lost when that is undone, and the copy it replaced is not in the list.
    expect(await p.list()).toHaveLength(1);
    await p.undo(r);
    expect(p.read('b.txt')).toBe('b.txt\n');
    const texts = await Promise.all((await p.list()).map((c) => p.open(c.id)));
    expect(texts.flatMap((c) => c.files.filter((f) => f.state === 'ready').map((f) => f.path)).sort()).toEqual(FILES);
  });

  it('names a changed file, writes nothing, and keeps the text it replaces', async () => {
    const { p, copy } = await kept(kind);
    p.write('b.txt', 'later\n');
    expect(await p.back(copy.id)).toMatchObject({ changed: ['b.txt'] });
    expect(FILES.map(p.read)).toEqual(['a.txt\n', 'later\n', 'c.txt\n']);
    expect(await route<KeptCopyText>(p.dir, 'copy-file', { id: copy.id, path: 'b.txt' })).toEqual({
      old: 'later\n',
      new: 'mine b.txt\n',
    });
    await p.back(copy.id, { over: ['b.txt'] });
    expect(FILES.map(p.read)).toEqual(FILES.map((f) => `mine ${f}\n`));
    const own = (await p.list()).find((c) => c.title === 'Your text before a copy came back');
    await p.back(own?.id ?? '', { paths: ['b.txt'] });
    expect(p.read('b.txt')).toBe('later\n');
  });

  it('is refused from another project, and gone once it is removed', async () => {
    const { p, copy } = await kept(kind);
    const other = project();
    expect(await other.list()).toEqual([]);
    for (const act of [other.open, other.back, other.remove]) await expect(act(copy.id)).rejects.toThrow('gone');
    expect(FILES.map(p.read)).toEqual(FILES.map((f) => `${f}\n`));
    await p.remove(copy.id);
    expect(await p.list()).toEqual([]);
    await expect(p.back(copy.id)).rejects.toThrow('gone');
  });
});

describe('a copy of another worktree', () => {
  const tree = (p: Project) => {
    const dir = path.join(realpathSync(tempDir()), 'tree');
    p.sh(['worktree', 'add', '-q', '-b', 'side', dir]);
    mkdirSync(path.join(dir, 'sub'));
    writeFileSync(path.join(dir, 'sub/new.txt'), 'mine\n');
    return dir;
  };

  it('goes back there, and into this folder once that one is gone', async () => {
    const p = project();
    const dir = tree(p);
    const discard = () => gitRoute(path.join(dir, 'sub'), 'discard', new URLSearchParams(), { paths: ['new.txt'] });
    await discard();
    const [first] = await p.list();
    expect(await p.open(first.id)).toMatchObject({ where: 'tree' });
    await p.back(first.id);
    expect(readFileSync(path.join(dir, 'sub/new.txt'), 'utf8')).toBe('mine\n');
    await discard();
    p.sh(['worktree', 'remove', '--force', dir]);
    const [second] = await p.list();
    expect((await p.open(second.id)).where).toBeUndefined();
    await p.back(second.id);
    expect(p.read('sub/new.txt')).toBe('mine\n');
  });
});

describe('the titles', () => {
  it('say what was undone, also of an older copy', async () => {
    const p = project();
    const change = (...files: string[]) => {
      for (const f of files) p.write(f, 'mine\n');
    };
    change(...FILES);
    await p.discard({ paths: FILES, all: true });
    change('a.txt');
    const { undone: one } = await p.discard({ paths: ['a.txt'] });
    change('a.txt', 'b.txt');
    await p.discard({ paths: ['a.txt', 'b.txt'] });
    const old = path.join(STATE_DIR, 'undone', one?.id ?? '', 'copy.json');
    const { repo: _repo, files, ...rest } = JSON.parse(readFileSync(old, 'utf8'));
    writeFileSync(old, JSON.stringify({ ...rest, files: files.map(({ n: _n, ...f }: { n: number }) => f) }));
    const copies = await p.list();
    expect(copies.map((c) => c.title).sort()).toEqual([
      'You undid 2 files',
      'You undid a.txt',
      'You undid all changes',
    ]);
    await p.back(`undo:${one?.id}`);
    expect(p.read('a.txt')).toBe('mine\n');
  });
});

it('the texts of a copy stay when the files were old', async () => {
  const p = project();
  p.write('a.txt', 'mine\n');
  utimesSync(p.at('a.txt'), 1_600_000_000, 1_600_000_000);
  await p.discard({ paths: ['a.txt'] });
  undone.prune();
  await p.back((await p.list())[0].id);
  expect(p.read('a.txt')).toBe('mine\n');
});

describe("git's stash", () => {
  it('brings back a deleted, a new, a binary, an executable and a linked file, and stages none', async () => {
    const p = project();
    const bytes = Buffer.from([0, 255, 1, 254]);
    const odd = 'dir/od"d [x].txt';
    unlinkSync(p.at('a.txt'));
    mkdirSync(p.at('dir'));
    p.write(odd, 'new\n');
    p.write('pic.bin', bytes);
    p.write('run.sh', '#!/bin/sh\n');
    chmodSync(p.at('run.sh'), 0o755);
    symlinkSync('b.txt', p.at('link'));
    p.write('c.txt', 'staged\n');
    p.sh(['add', 'c.txt']);
    const before = p.sh(['status', '--porcelain', '-uall']);
    p.sh(['stash', 'push', '-q', '-u']);
    const [copy] = await p.list();
    expect(copy).toMatchObject({ kind: 'terminal', title: 'Made in a terminal', files: 6 });
    expect(copy.until).toBeUndefined();
    expect((await p.open(copy.id)).files.find((f) => f.path === 'pic.bin')?.binary).toBe(true);
    const r = await p.back(copy.id);
    expect(p.sh(['status', '--porcelain', '-uall'])).toBe(before.replace('M  c.txt', ' M c.txt'));
    expect(existsSync(p.at('a.txt'))).toBe(false);
    expect([p.read(odd), readFileSync(p.at('pic.bin'))]).toEqual(['new\n', bytes]);
    expect(statSync(p.at('run.sh')).mode & 0o111).toBe(0o111);
    expect(lstatSync(p.at('link')).isSymbolicLink() && readlinkSync(p.at('link'))).toBe('b.txt');
    expect(await p.open(copy.id)).toMatchObject({ lost: 0, files: Array(6).fill({ state: 'there' }) });
    await p.undo(r);
    expect(p.sh(['status', '--porcelain', '-uall'])).toBe('');
  });

  it('counts a text that is only staged in the copy as lost', async () => {
    const p = project();
    p.write('a.txt', 'only staged\n');
    p.sh(['add', 'a.txt']);
    p.write('a.txt', 'on disk\n');
    p.sh(['stash', 'push', '-q']);
    const [copy] = await p.list();
    await p.back(copy.id);
    expect(await p.open(copy.id)).toMatchObject({ lost: 1, files: [{ state: 'there' }] });
  });

  it('lists what a pull left, whose clash counts as changed and comes back unstaged', async () => {
    const p = project();
    p.write('a.txt', 'theirs\n');
    p.sh(['commit', '-qam', 'theirs']);
    p.sh(['checkout', '-q', '-b', 'mine', 'HEAD~1']);
    p.write('a.txt', 'mine\n');
    p.sh(['merge', '-q', '--ff-only', '--autostash', 'main']);
    const [copy] = await p.list();
    expect(copy).toMatchObject({ kind: 'pull', title: 'Did not fit after a pull', files: 1 });
    expect((await p.open(copy.id)).files).toMatchObject([{ state: 'changed' }]);
    await p.back(copy.id, { over: ['a.txt'] });
    expect(p.read('a.txt')).toBe('mine\n');
    expect(p.sh(['ls-files', '-u'])).not.toBe('');
    expect(await p.open(copy.id)).toMatchObject({ lost: 0, files: [{ state: 'there' }] });
  });

  it('removes one entry and leaves the others', async () => {
    const p = project();
    for (const f of FILES) {
      p.write(f, 'mine\n');
      p.sh(['stash', 'push', '-q', '-m', f]);
    }
    const copies = await p.list();
    await p.remove(copies.find((c) => c.title === 'b.txt')?.id ?? '');
    expect((await p.list()).map((c) => c.title).sort()).toEqual(['a.txt', 'c.txt']);
  });
});
