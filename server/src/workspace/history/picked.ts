import path from 'node:path';
import type { GitFile, GitStatus } from '../../../../shared/protocol.js';
import { relPaths } from '../paths.js';
import type { Body } from './actionArgs.js';
import { EMPTY_TREE, git, LITERAL } from './gitExec.js';
import { guardedGit } from './guard.js';

// The ticks of a commit: `files` go in whole, `parts` as they are staged. Without either, what is staged goes in.
export const picks = (body: Body) => Array.isArray(body.files) || Array.isArray(body.parts);

const list = (cwd: string, v: unknown) => (Array.isArray(v) && v.length ? relPaths(cwd, v) : []);
const names = (out: string) => out.split('\0').filter(Boolean);

// A list of names can be longer than a command line, so git reads it from its input.
const withPaths = (cwd: string, args: string[], paths: string[]) =>
  paths.length
    ? guardedGit(
        cwd,
        [...args, '--pathspec-from-file=-', '--pathspec-file-nul'],
        undefined,
        LITERAL,
        `${paths.join('\0')}\0`,
      )
    : undefined;

// The old paths of staged renames to `paths`, from cwd; one outside it starts with `../`.
export async function renamedFrom(cwd: string, paths: string[]) {
  const [out, top] = await Promise.all([
    git(cwd, ['diff', '--cached', '-M', '--name-status', '-z', '--no-relative', 'HEAD'], [0, 128]),
    git(cwd, ['rev-parse', '--show-prefix']),
  ]);
  const prefix = top.replace(/\n$/, '');
  const parts = out.split('\0');
  const olds: string[] = [];
  for (let i = 0; i < parts.length - 1; i += 2) {
    if (!/^[RC]/.test(parts[i])) continue;
    const [from, to] = [parts[i + 1], parts[i + 2]];
    if (parts[i][0] === 'R' && paths.some((p) => prefix + p === to)) olds.push(path.posix.relative(prefix, from));
    i++;
  }
  return olds;
}

// Makes the index hold the ticked files and no other file of the folder. Those outside it stay as they are.
export async function stagePicked(cwd: string, body: Body) {
  const files = list(cwd, body.files);
  const picked = new Set([...files, ...list(cwd, body.parts)]);
  if (!picked.size && !body.amend) throw new Error('Choose files');
  const [staged, dirty, olds] = await Promise.all([
    git(cwd, ['diff', '--cached', '--name-only', '-z', '--relative', '--no-renames', '--diff-filter=u']).then(names),
    git(cwd, ['ls-files', '-z', '--modified', '--deleted', '--others', '--exclude-standard']).then(names),
    // The old name of a staged rename goes along with the new one.
    renamedFrom(cwd, [...picked]),
  ]);
  // A repository inside the folder is listed with a slash at its end.
  const changed = new Set(dirty.map((p) => p.replace(/\/$/, '')));
  const others = staged.filter((p) => !picked.has(p) && !olds.includes(p));
  await withPaths(cwd, ['reset', '-q'], others);
  await withPaths(
    cwd,
    ['add', '-A'],
    files.filter((p) => changed.has(p)),
  );
}

const MAX_NAMES = 200;
const MAX_HALF = 100;

// What a commit of the ticked files would change, up to `max` characters.
export async function pickedDiff(cwd: string, body: Body, max: number) {
  const files = list(cwd, body.files);
  const parts = list(cwd, body.parts);
  const base = (await git(cwd, ['rev-parse', '--verify', '-q', 'HEAD'], [0, 1])).trim() || EMPTY_TREE;
  const [loose, olds, top] = await Promise.all([
    git(cwd, ['ls-files', '-z', '--others', '--exclude-standard']).then((o) => new Set(names(o))),
    renamedFrom(cwd, files),
    git(cwd, ['rev-parse', '--show-prefix']),
  ]);
  const read = (args: string[], paths: string[]) =>
    paths.length ? git(cwd, ['diff', ...args, base, '--', ...paths.slice(0, MAX_NAMES)], [0], LITERAL) : '';
  let diff = await read(['-M'], [...files.filter((p) => !loose.has(p)), ...olds]);
  diff += await read(['--cached'], parts);
  for (const file of files.filter((p) => loose.has(p))) {
    if (diff.length >= max) return diff;
    diff += await git(cwd, ['diff', '--no-index', '--', '/dev/null', file], [0, 1]);
  }
  // What is staged outside the folder goes into the commit too.
  const outside = top.trim() ? [':/', `:(top,exclude)${top.trim()}`] : [];
  return outside.length ? diff + (await git(cwd, ['diff', '--cached', '--no-relative', base, '--', ...outside])) : diff;
}

const HUNKS = ['diff', '-U0', '--no-color', '--no-ext-diff', '--no-textconv', '--no-renames'];
const hunks = async (cwd: string, args: string[], file: string) =>
  (await git(cwd, [...HUNKS, ...args, '--', file], [0], LITERAL)).split('\n').filter((l) => l.startsWith('@@ ')).length;

// The files with something staged and something not, and how many of their changes are staged.
export async function halfStaged(cwd: string, files: GitFile[]): Promise<GitStatus['parts']> {
  const staged = new Set(files.filter((f) => f.staged).map((f) => f.path));
  const half = files.filter((f) => !f.staged && staged.has(f.path)).slice(0, MAX_HALF);
  if (!half.length) return undefined;
  const base = (await git(cwd, ['rev-parse', '--verify', '-q', 'HEAD'], [0, 1])).trim() || EMPTY_TREE;
  return Object.fromEntries(
    await Promise.all(
      half.map(async ({ path: file }) => {
        const [has, of] = await Promise.all([hunks(cwd, ['--cached', base], file), hunks(cwd, [base], file)]);
        return [file, { in: has, of }];
      }),
    ),
  );
}
