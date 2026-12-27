import { createHash, randomUUID } from 'node:crypto';
import { constants, createReadStream } from 'node:fs';
import { copyFile, lstat, mkdir, readdir, readlink, rename, rm, stat, symlink } from 'node:fs/promises';
import path from 'node:path';
import type { Undone } from '../../../shared/protocol.js';
import { readJson, writeJson } from '../../../shared/node/json.js';
import { errText } from '../../../shared/util.js';
import { STATE_DIR } from '../config.js';
import { log } from '../log.js';
import { git, LITERAL } from './history/gitExec.js';
import { mainCheckout } from './checkout.js';
import { insideReal, real } from './paths.js';

// Copies of what an undo takes away, one folder each: `copy.json` and the files under their number in it. They need no
// git, so an undo in a chat can use them too.
const STORE = path.join(STATE_DIR, 'undone');
const KEEP_MS = 7 * 24 * 60 * 60_000;
export const GONE = 'That copy is gone. Mekk keeps copies for 7 days';
export const NOT_BACK = 'Nothing was brought back';

// What stands at a path: `none`, `other` for a folder, `link <target>` or `file <x or -> <hash>`.
type State = string;
export type Kept = {
  path: string;
  // The number its text is stored under. Older copies have it by their place in the list.
  n: number;
  was: State;
  // Missing when the server stopped before the undo was done.
  after?: State;
  // Mode and hash in git's index, null when it is not in there. Missing outside git and for a file in conflict.
  index?: string | null;
  indexAfter?: string | null;
};
// What a copy says of itself in Kept copies. Without a title it is named after its files, and a hidden one has no text of
// your own.
type Named = { title?: string; hidden?: true };
// was: what the copy it took the place of said, for when this one comes back.
export type Copy = Named & Home & { id: string; dir: string; at: number; files: Kept[]; was?: Named };

export const OWN_TEXT = 'Your text before a copy came back';

// The project a folder is of, and where in its checkout it is. Kept with a copy, as a worktree can be gone later.
export type Home = { repo?: string; sub?: string };
export const homeOf = async (dir: string): Promise<Home> => {
  const [repo, [, sub]] = await Promise.all([projectOf(dir), topOf(dir)]);
  return { repo, ...(sub && { sub }) };
};

// The project a folder belongs to: the main checkout for all its worktrees, or the folder itself outside git.
export const projectOf = async (dir: string) => real(await mainCheckout(dir).catch(() => dir));

const folder = (id: string) => path.join(STORE, id);
export const textFile = (copy: Copy, f: Kept) => path.join(folder(copy.id), String(f.n));
const same = (a?: string | null, b?: string | null) => a !== undefined && a === b;

async function lookAt(abs: string) {
  try {
    return await lstat(abs);
  } catch (err) {
    if (['ENOENT', 'ENOTDIR'].includes((err as NodeJS.ErrnoException).code ?? '')) return null;
    throw err;
  }
}

async function hashOf(abs: string) {
  const hash = createHash('sha256');
  for await (const piece of createReadStream(abs)) hash.update(piece as Buffer);
  return hash.digest('hex');
}

// `text` is where the text is read, when that is a copy of the file.
export async function stateOf(abs: string, text = abs): Promise<State> {
  const st = await lookAt(abs);
  if (!st) return 'none';
  if (st.isSymbolicLink()) return `link ${await readlink(abs)}`;
  return st.isFile() ? `file ${st.mode & 0o100 ? 'x' : '-'} ${await hashOf(text)}` : 'other';
}

export async function indexOf(dir: string, paths: string[]) {
  const out = await git(dir, ['ls-files', '-s', '-z', '--', ...paths], [0], LITERAL).catch(() => null);
  if (out === null) return () => undefined;
  const found = new Map<string, string | undefined>();
  for (const line of out.split('\0').filter(Boolean)) {
    const [entry, file] = [line.slice(0, line.indexOf('\t')), line.slice(line.indexOf('\t') + 1)];
    const [mode, hash, stage] = entry.split(' ');
    found.set(file, stage === '0' ? `${mode} ${hash}` : undefined);
  }
  return (p: string) => (found.has(p) ? found.get(p) : null);
}

async function save(dir: string, paths: string[], named: Named & { was?: Named }): Promise<Copy> {
  const copy: Copy = { id: randomUUID(), dir, at: Date.now(), files: [], ...named };
  try {
    Object.assign(copy, await homeOf(dir));
    await mkdir(folder(copy.id), { recursive: true, mode: 0o700 });
    const index = await indexOf(dir, paths);
    for (const p of new Set(paths)) {
      const abs = path.resolve(dir, p);
      const kept = path.join(folder(copy.id), String(copy.files.length));
      const isFile = (await lookAt(abs))?.isFile();
      // On one disk this takes no space until the file changes.
      if (isFile) await copyFile(abs, kept, constants.COPYFILE_FICLONE);
      const was = await stateOf(abs, isFile ? kept : abs);
      if (was !== 'other') copy.files.push({ path: p, n: copy.files.length, was, index: index(p) });
    }
    await writeJson(path.join(folder(copy.id), 'copy.json'), copy);
    return copy;
  } catch (err) {
    await rm(folder(copy.id), { recursive: true, force: true }).catch(() => undefined);
    const full = (err as NodeJS.ErrnoException).code === 'ENOSPC';
    throw new Error(`Mekk could not keep a copy, because ${full ? 'the disk has no space left' : errText(err)}`);
  }
}

async function putFile(copy: Copy, f: Kept, abs: string) {
  if (f.was === 'none') return rm(abs, { force: true });
  await mkdir(path.dirname(abs), { recursive: true });
  const tmp = `${abs}.${randomUUID()}.tmp`;
  try {
    if (f.was.startsWith('link ')) await symlink(f.was.slice(5), tmp);
    else await copyFile(textFile(copy, f), tmp, constants.COPYFILE_FICLONE);
    await rename(tmp, abs);
  } catch (err) {
    await rm(tmp, { force: true });
    throw err;
  }
}

// What was staged is staged again, unless the file was staged anew since.
async function putIndex(dir: string, files: Kept[]) {
  const now = await indexOf(
    dir,
    files.map((f) => f.path),
  );
  const back = files.filter((f) => !same(f.index, f.indexAfter) && same(now(f.path), f.indexAfter));
  if (!back.length) return;
  const prefix = (await git(dir, ['rev-parse', '--show-prefix'])).replace(/\n$/, '');
  const lines: string[] = [];
  for (const { path: p, index } of back) {
    const [mode, hash] = index?.split(' ') ?? ['0', '0'.repeat(40)];
    // Git may have cleaned up a text that was only staged.
    const lost = index && (await git(dir, ['cat-file', '-e', hash]).catch(() => null)) === null;
    if (lost) continue;
    lines.push(`${mode} ${hash} 0\t${path.posix.join(prefix, p)}\0`);
  }
  if (lines.length) await git(dir, ['update-index', '-z', '--index-info'], [0], undefined, lines.join(''));
}

// `dir` is another folder than the copy's when that one is gone.
async function putBack(copy: Copy, files = copy.files, dir = copy.dir) {
  for (const f of files) {
    const abs = path.resolve(dir, f.path);
    if ((await stateOf(abs)) !== f.was) await putFile(copy, f, abs);
  }
  await putIndex(dir, files);
}

async function noteAfter(copy: Copy) {
  const index = await indexOf(
    copy.dir,
    copy.files.map((f) => f.path),
  );
  for (const f of copy.files) {
    f.after = await stateOf(path.resolve(copy.dir, f.path));
    f.indexAfter = index(f.path);
  }
  return copy.files.some((f) => f.after !== f.was || f.indexAfter !== f.index);
}

type Keep = Named & { was?: Named; nothing?: string };

// `nothing` starts the sentence when no copy can be made.
async function keep(
  dir: string,
  paths: string[],
  undo: () => Promise<unknown>,
  { nothing = 'Nothing was undone', ...named }: Keep,
): Promise<{ undone?: Undone }> {
  await dropOldCopies().catch(() => undefined);
  if (!paths.length) {
    await undo();
    return {};
  }
  const copy = await save(path.resolve(dir), paths, named).catch((err) => {
    throw new Error(`${nothing}. ${errText(err)}`);
  });
  const drop = () => rm(folder(copy.id), { recursive: true, force: true }).catch(() => undefined);
  try {
    await undo();
  } catch (err) {
    // Half an undo is taken back. When that fails too, the copy stays.
    await noteAfter(copy);
    await putBack(copy);
    await drop();
    throw err;
  }
  if (!(await noteAfter(copy))) {
    await drop();
    return {};
  }
  await writeJson(path.join(folder(copy.id), 'copy.json'), copy);
  return { undone: { id: copy.id, files: copy.files.map((f) => f.path) } };
}

// One at a time, so that two presses never read a file the other is writing.
let last: Promise<unknown> = Promise.resolve();
function inTurn<T>(run: () => Promise<T>): Promise<T> {
  const next = last.then(run, run);
  last = next.catch(() => undefined);
  return next;
}

// Keeps a copy of these files in `dir`, then runs `undo` on them. Without a copy nothing is undone, and both apps offer
// Retry when they read "Nothing was undone".
export const keepingCopy = (dir: string, paths: string[], undo: () => Promise<unknown>, how: Keep = {}) =>
  inTurn(() => keep(dir, paths, undo, how));

// As `keepingCopy`, before a copy of `title` is brought back. The text it replaces is listed when it was your own.
export const keepingText = (
  dir: string,
  paths: string[],
  back: () => Promise<unknown>,
  { own, was }: { own: boolean; was?: Named },
) =>
  keepingCopy(dir, paths, back, {
    nothing: NOT_BACK,
    title: OWN_TEXT,
    ...(!own && { hidden: true }),
    ...(was && { was }),
  });

const readCopy = async (id: string) => {
  const copy = await readJson<Copy | null>(path.join(folder(id), 'copy.json'), null);
  if (!copy) return null;
  for (const [i, f] of copy.files.entries()) f.n ??= i;
  // One from before copies said it, while its folder is still there.
  if (!copy.repo && (await lookAt(copy.dir))) copy.repo = await projectOf(copy.dir);
  return copy;
};

// The copy with this id, when it is of the project `dir` is in.
export async function undoneCopy(dir: string, id: string) {
  await dropOldCopies();
  const copy = /^[0-9a-f-]{36}$/.test(id) ? await readCopy(id) : null;
  if (!copy?.repo || copy.repo !== (await projectOf(dir))) throw new Error(GONE);
  return copy;
}

export async function undoneCopies(repo: string) {
  await dropOldCopies().catch(() => undefined);
  const all = await Promise.all((await readdir(STORE).catch(() => [])).map(readCopy));
  return all.filter((c) => c !== null).filter((c) => c.repo === repo && !c.hidden);
}

export const removeUndone = (dir: string, id: string) =>
  inTurn(async () => {
    const copy = await undoneCopy(dir, id);
    await rm(folder(copy.id), { recursive: true, force: true });
  });

// `there` when the file is as in the copy already, `ready` when it is as the undo left it.
export async function undoneState(dir: string, f: Kept, index: (p: string) => string | null | undefined) {
  const now = await stateOf(path.resolve(dir, f.path));
  const onlyStaged = f.was === f.after && !same(f.index, f.indexAfter) && same(index(f.path), f.indexAfter);
  if (now === f.was) return onlyStaged ? 'ready' : 'there';
  return now === f.after ? 'ready' : 'changed';
}

const topOf = (dir: string) =>
  git(dir, ['rev-parse', '--show-toplevel', '--show-prefix'])
    .then((s) => s.split('\n'))
    .catch(() => [dir, '']);

// Throws for a file that would now be written elsewhere, through a folder that became a link. One that always was outside
// the project comes back where it was.
export async function refuseOutside(dir: string, files: string[]) {
  const [root, prefix] = await topOf(dir);
  for (const p of files) {
    const always = path.posix.join(prefix, p).startsWith('../');
    if (!always && !(await insideReal(root, path.resolve(dir, p)))) throw new Error(`${p} is outside the project now`);
  }
}

async function changedIn(dir: string, files: Kept[]) {
  const index = await indexOf(
    dir,
    files.map((f) => f.path),
  );
  const changed: string[] = [];
  for (const f of files) if ((await undoneState(dir, f, index)) === 'changed') changed.push(f.path);
  return changed;
}

// What the copy says that takes the place of this one. Bringing back what a copy replaced takes that copy's text away again,
// so it is named as that copy was.
function named(copy: Copy, changed: boolean): Named & { was: Named } {
  const was: Named = { ...(copy.title && { title: copy.title }), ...(copy.hidden && { hidden: true }) };
  const { hidden, ...title } = copy.was ?? { title: OWN_TEXT, hidden: true as const };
  return { ...title, ...(hidden && !changed && { hidden }), was };
}

// Puts files of a copy back into `into`. Those that changed since are named and nothing is written, unless they are in
// `over`. What stood there is kept in a copy of its own, so that this can be undone too, and what came back leaves this one.
export const bringBack = (dir: string, id: string, over: true | string[], paths?: string[], into?: string) =>
  inTurn(async (): Promise<{ undone?: Undone; changed?: string[] }> => {
    const copy = await undoneCopy(dir, id);
    const to = into ?? copy.dir;
    const files = paths ? copy.files.filter((f) => paths.includes(f.path)) : copy.files;
    if (files.length < (paths?.length ?? 0) || !files.length) throw new Error(GONE);
    const names = files.map((f) => f.path);
    await refuseOutside(to, names);
    const changed = await changedIn(to, files);
    if (over !== true && changed.some((p) => !over.includes(p))) return { changed };
    const r = await keep(to, names, () => putBack(copy, files, to), {
      nothing: NOT_BACK,
      ...named(copy, changed.length > 0),
    });
    await takeOut(copy, files);
    return r;
  });

async function takeOut(copy: Copy, files: Kept[]) {
  const left = copy.files.filter((f) => !files.includes(f));
  if (!left.length) return rm(folder(copy.id), { recursive: true, force: true });
  await writeJson(path.join(folder(copy.id), 'copy.json'), { ...copy, files: left });
  for (const f of files) await rm(textFile(copy, f), { force: true });
}

export async function dropOldCopies() {
  for (const id of await readdir(STORE).catch(() => [])) {
    const copy = await readJson<Copy | null>(path.join(folder(id), 'copy.json'), null);
    // One without its list was cut off while it was made.
    const at = copy?.at ?? (await stat(folder(id)).catch(() => null))?.mtimeMs ?? Date.now();
    if (Date.now() - at > KEEP_MS) await rm(folder(id), { recursive: true, force: true });
  }
}

export function startDroppingCopies() {
  const drop = () => void dropOldCopies().catch((err) => log('git', 'could not remove old copies', err));
  drop();
  setInterval(drop, 6 * 60 * 60_000).unref();
}
