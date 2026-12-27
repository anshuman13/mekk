import { createHash } from 'node:crypto';
import { lstat, readlink, rm } from 'node:fs/promises';
import path from 'node:path';
import { git } from '../git.js';
import { LITERAL } from '../history/gitExec.js';
import { guardedGit } from '../history/guard.js';
import { keepingText, refuseOutside } from '../undone.js';
import { type KeptItem, diskSide, eachOf, gitSide } from './sides.js';

// The entries of git's stash as kept copies. A stash commit has the last commit as its first parent, what was staged as its
// second and the new files as its third. Nothing here pops one or stages a file.

export type Stashed = { hash: string; at: number; kind: 'pull' | 'terminal'; title: string };
// A file as `<mode> <hash>`, null where it is not. new: it is in the third parent.
type Change = { path: string; was: string | null; kept: string | null; new?: true };

const PLAIN = 'Made in a terminal';
const NO_MESSAGE = /^(WIP on |Created via "git stash store")/;

function named(subject: string): Pick<Stashed, 'kind' | 'title'> {
  if (subject === 'autostash') return { kind: 'pull', title: 'Did not fit after a pull' };
  const title = NO_MESSAGE.test(subject) ? '' : subject.replace(/^On .+?: /, '').trim();
  return { kind: 'terminal', title: title || PLAIN };
}

export const rootOf = (cwd: string) => git(cwd, ['rev-parse', '--show-toplevel']).then((s) => s.replace(/\n$/, ''));

export async function stashList(cwd: string): Promise<Stashed[]> {
  const out = await git(cwd, ['stash', 'list', '-z', '--format=%H%x1f%ct%x1f%gs']).catch(() => '');
  return out
    .split('\0')
    .filter(Boolean)
    .map((line) => {
      const [hash, at, ...subject] = line.split('\x1f');
      return { hash, at: Number(at) * 1000, ...named(subject.join('\x1f')) };
    });
}

const NONE = /^0+$/;
const SUBMODULE = '160000';

async function between(root: string, from: string, to: string): Promise<Change[]> {
  const out = await git(root, ['diff', '--raw', '-z', '--no-renames', '--no-abbrev', from, to]);
  const parts = out.split('\0');
  const found: Change[] = [];
  for (let i = 0; i + 1 < parts.length; i += 2) {
    const [was, now, old, kept] = parts[i].slice(1).split(' ');
    if (was === SUBMODULE || now === SUBMODULE) continue;
    const entry = (mode: string, hash: string) => (NONE.test(hash) ? null : `${mode} ${hash}`);
    found.push({ path: parts[i + 1], was: entry(was, old), kept: entry(now, kept) });
  }
  return found;
}

export async function stashChanges(root: string, hash: string): Promise<Change[]> {
  const [tracked, loose] = await Promise.all([
    between(root, `${hash}^1`, hash),
    git(root, ['ls-tree', '-r', '-z', '--full-tree', `${hash}^3`]).catch(() => ''),
  ]);
  const made = loose
    .split('\0')
    .filter(Boolean)
    .map((line): Change => {
      const tab = line.indexOf('\t');
      const [mode, , blob] = line.slice(0, tab).split(' ');
      return { path: line.slice(tab + 1), was: null, kept: `${mode} ${blob}`, new: true };
    });
  return [...tracked, ...made];
}

const blobHash = (text: string, like: string) => {
  const data = Buffer.from(text);
  return createHash(like.length > 40 ? 'sha256' : 'sha1')
    .update(`blob ${data.length}\0`)
    .update(data)
    .digest('hex');
};

const quoted = (p: string) => `"${p.replace(/[\\"]/g, '\\$&').replace(/\n/g, '\\n')}"`;

// The files on disk as git would store them.
async function onDisk(root: string, paths: string[], like: string) {
  const found = new Map<string, string | null>();
  const files: [string, string][] = [];
  for (const p of paths) {
    const abs = path.join(root, p);
    const st = await lstat(abs).catch(() => null);
    if (st?.isSymbolicLink()) found.set(p, `120000 ${blobHash(await readlink(abs), like)}`);
    else if (st?.isFile()) files.push([p, st.mode & 0o100 ? '100755' : '100644']);
    else found.set(p, st ? 'other' : null);
  }
  if (!files.length) return found;
  // Each path is read with its own filters, such as the one for line ends.
  const names = files.map(([p]) => `${quoted(p)}\n`).join('');
  const hashes = (await git(root, ['hash-object', '--stdin-paths'], [0], undefined, names)).split('\n');
  for (const [i, [p, mode]] of files.entries()) found.set(p, `${mode} ${hashes[i]}`);
  return found;
}

const blobOf = (entry?: string | null) => entry?.split(' ')[1];

type StashFile = KeptItem & Change;

export async function openStash(root: string, hash: string) {
  const [changes, staged, unmerged] = await Promise.all([
    stashChanges(root, hash),
    between(root, `${hash}^1`, `${hash}^2`),
    git(root, ['ls-files', '-u', '-z']),
  ]);
  const torn = new Set(unmerged.split('\0').map((l) => l.slice(l.indexOf('\t') + 1)));
  const now = await onDisk(root, [...new Set([...changes, ...staged].map((c) => c.path))], hash);
  const files = changes.map((c): StashFile => {
    const at = now.get(c.path);
    const state = torn.has(c.path) ? 'changed' : at === c.kept ? 'there' : at === c.was ? 'ready' : 'changed';
    const side = async (entry: string | null) => (entry ? gitSide(root, blobOf(entry) ?? '') : null);
    return {
      ...c,
      state,
      now: () => diskSide(path.join(root, c.path)),
      copy: () => side(c.kept),
      before: () => side(c.was),
    };
  });
  const lost = new Set(files.filter((f) => f.state !== 'there').map((f) => f.path));
  for (const s of staged) {
    const known = [s.was, changes.find((c) => c.path === s.path)?.kept, now.get(s.path)].map(blobOf);
    if (s.kept && !known.includes(blobOf(s.kept))) lost.add(s.path);
  }
  return { files, lost: lost.size };
}

export async function bringStashBack(root: string, { hash, title }: Stashed, files: StashFile[]) {
  const names = files.map((f) => f.path);
  await refuseOutside(root, names);
  const restore = async (source: string, some: StashFile[]) => {
    const paths = some.map((f) => f.path);
    if (paths.length)
      await guardedGit(root, ['restore', `--source=${source}`, '--worktree', '--', ...paths], undefined, LITERAL);
  };
  return keepingText(
    root,
    names,
    async () => {
      for (const f of files) if (!f.kept) await rm(path.join(root, f.path), { force: true });
      await restore(
        hash,
        files.filter((f) => f.kept && !f.new),
      );
      await restore(
        `${hash}^3`,
        files.filter((f) => f.new),
      );
    },
    { own: files.some((f) => f.state === 'changed'), was: { title, hidden: true } },
  );
}

export const stashCounts = (root: string, all: Stashed[]) =>
  eachOf(all, async (s) => ({ ...s, files: (await stashChanges(root, s.hash)).length }));
