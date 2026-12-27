import { lstat, readFile, readlink } from 'node:fs/promises';
import type { KeptCopyText, KeptState } from '../../../../shared/protocol.js';
import { fileDiff } from '../../../../shared/text/lineDiff.js';
import { git } from '../git.js';

// The two texts of a kept file, as a page shows them.

const MAX_TEXT = 1_000_000;
const BINARY = Symbol('binary');
// Null for no file.
export type Side = string | null | typeof BINARY;

export const sideOf = (data: Buffer | null): Side => {
  if (!data) return null;
  return data.length > MAX_TEXT || data.subarray(0, 8192).includes(0) ? BINARY : data.toString('utf8');
};

export async function diskSide(abs: string): Promise<Side> {
  const st = await lstat(abs).catch(() => null);
  if (!st) return null;
  if (st.isSymbolicLink()) return readlink(abs);
  return !st.isFile() || st.size > MAX_TEXT ? BINARY : sideOf(await readFile(abs));
}

// `name` is a blob, or a commit with a path. Null when there is none.
export async function gitSide(cwd: string, name: string): Promise<Side> {
  const size = await git(cwd, ['cat-file', '-s', name]).catch(() => null);
  if (size === null) return null;
  if (Number(size) > MAX_TEXT) return BINARY;
  const text = await git(cwd, ['cat-file', 'blob', name]);
  return text.slice(0, 8192).includes('\0') ? BINARY : text;
}

// The last commit's text, or `other` where there is no commit.
export async function committedSide(cwd: string, file: string, other: Side) {
  const none = (await git(cwd, ['rev-parse', '--verify', '-q', 'HEAD']).catch(() => null)) === null;
  return none ? other : gitSide(cwd, `HEAD:./${file}`);
}

export type KeptItem = {
  path: string;
  state: KeptState;
  now: () => Promise<Side>;
  copy: () => Promise<Side>;
  before: () => Promise<Side>;
};

export async function textsOf(f: KeptItem): Promise<KeptCopyText> {
  const [old, kept] = await Promise.all([f.state === 'there' ? f.before() : f.now(), f.copy()]);
  if (old === BINARY || kept === BINARY) return { old: '', new: '', binary: true };
  return { old: old ?? '', new: kept ?? '' };
}

export async function countsOf(f: KeptItem) {
  const { old, new: kept, binary } = await textsOf(f);
  if (binary) return { path: f.path, state: f.state, add: 0, del: 0, binary };
  const lines = fileDiff(old, kept);
  const count = (mark: string) => lines.filter(([m]) => m === mark).length;
  return { path: f.path, state: f.state, add: count('+'), del: count('-') };
}

// A few at a time, as each can start git.
export async function eachOf<T, R>(all: T[], run: (one: T) => Promise<R>) {
  const out: R[] = [];
  for (let i = 0; i < all.length; i += 8) out.push(...(await Promise.all(all.slice(i, i + 8).map(run))));
  return out;
}
