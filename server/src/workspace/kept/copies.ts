import { existsSync } from 'node:fs';
import { mkdir, readFile } from 'node:fs/promises';
import path from 'node:path';
import type { KeptCopy, KeptCopyPage, Undone } from '../../../../shared/protocol.js';
import { DAY } from '../../../../shared/time.js';
import { errText, inside, plural } from '../../../../shared/util.js';
import { savedChat } from '../../agent/allChats.js';
import type { KeptCopyAsk } from '../../host/protocol.js';
import { savedTrees } from '../chatTree.js';
import { dropHash } from '../history/stash.js';
import { real } from '../paths.js';
import {
  type Copy,
  GONE,
  NOT_BACK,
  bringBack,
  indexOf,
  projectOf,
  removeUndone,
  textFile,
  undoneCopies,
  undoneCopy,
  undoneState,
} from '../undone.js';
import { stateOf } from './files.js';
import { type KeptItem, committedSide, countsOf, diskSide, eachOf, sideOf, textsOf } from './sides.js';
import { bringStashBack, openStash, rootOf, stashCounts, stashList } from './stashed.js';
import { type ChatCopy, placeIn, undone, wentBack } from './undone.js';

// Every copy of text that left the files of a project, from three places: what Source control undid, what a chat undid or
// took back, and git's stash. The files of a chat belong to the agent host, so that one writes them.

type Back = { undone?: Undone; changed?: string[] };
export type AskHost = (req: KeptCopyAsk) => Promise<Back>;
type Open = Omit<KeptCopyPage, 'files'> & {
  files: KeptItem[];
  bring: (paths: string[], over: string[]) => Promise<Back>;
  remove: () => Promise<unknown>;
};

const KEPT = 7 * DAY;

const titleOf = ({ title, files }: Copy) =>
  title ?? `You undid ${files.length === 1 ? path.basename(files[0].path) : plural(files.length, 'file')}`;

async function chatTitle(owner: string, id: string) {
  const title = (await savedChat(owner).catch(() => null))?.title;
  return `${wentBack(id) ? 'Taken back' : 'Undone'} in ${title || 'a chat'}`;
}

const undoRow = (c: Copy): KeptCopy => ({
  id: `undo:${c.id}`,
  kind: 'undo',
  title: titleOf(c),
  at: c.at,
  until: c.at + KEPT,
  files: c.files.length,
});

const chatRow = async (owner: string, id: string, { at, files }: ChatCopy): Promise<KeptCopy> => ({
  id: `chat:${owner}/${id}`,
  kind: 'chat',
  title: await chatTitle(owner, id),
  at,
  until: at + KEPT,
  files: files.filter((f) => !f.back).length,
});

export async function keptCopies(cwd: string) {
  const repo = await projectOf(cwd);
  const [undos, chats, stashes] = await Promise.all([
    undoneCopies(repo),
    undone.list(repo),
    stashList(cwd).then((all) => stashCounts(cwd, all)),
  ]);
  const rows = [
    ...undos.map(undoRow),
    ...(await Promise.all(chats.map((c) => chatRow(c.owner, c.id, c.copy)))),
    ...stashes.map(({ hash, ...s }): KeptCopy => ({ id: `stash:${hash}`, ...s })),
  ];
  return { copies: rows.sort((a, b) => b.at - a.at) };
}

// The folder files go back into, and whose it is when that is not the one you are in.
async function placeOf(cwd: string, { dir, sub = '' }: { dir: string; sub?: string }, owner?: string) {
  if (!existsSync(dir)) return { into: path.join(await folderFor(cwd), sub) };
  const [mine, its] = await Promise.all([folderFor(cwd), folderFor(dir)]);
  if (mine === its) return { into: dir };
  const trees = Object.entries(await savedTrees().catch(() => ({})));
  const tree = trees.find(([, t]) => t.dir && inside(its, t.dir))?.[0];
  const title = owner ?? tree;
  return { into: dir, where: (title && (await savedChat(title).catch(() => null))?.title) || path.basename(its) };
}

const folderFor = async (dir: string) => real(await rootOf(dir).catch(() => dir));

async function openUndo(cwd: string, id: string): Promise<Open> {
  const copy = await undoneCopy(cwd, id);
  const { into, where } = await placeOf(cwd, copy);
  const index = await indexOf(
    into,
    copy.files.map((f) => f.path),
  );
  const files = await eachOf(copy.files, async (f): Promise<KeptItem> => {
    const kept = async () => {
      if (f.was === 'none') return null;
      return f.was.startsWith('link ') ? f.was.slice(5) : sideOf(await readFile(textFile(copy, f)));
    };
    return {
      path: f.path,
      state: await undoneState(into, f, index),
      now: () => diskSide(path.resolve(into, f.path)),
      copy: kept,
      before: async () => committedSide(into, f.path, await kept()),
    };
  });
  return {
    ...undoRow(copy),
    where,
    files,
    lost: files.filter((f) => f.state !== 'there').length,
    bring: async (paths, over) => {
      await mkdir(into, { recursive: true });
      return bringBack(cwd, id, over, paths, into);
    },
    remove: () => removeUndone(cwd, id),
  };
}

async function openChat(cwd: string, name: string, ask: AskHost): Promise<Open> {
  const repo = await projectOf(cwd);
  const hit = (await undone.list(repo)).find((c) => `${c.owner}/${c.id}` === name);
  if (!hit) throw new Error(GONE);
  const { owner, id, copy } = hit;
  const { into, where } = await placeOf(cwd, copy, owner);
  const files = await eachOf(
    copy.files.filter((f) => !f.back),
    async (f): Promise<KeptItem> => {
      const abs = placeIn(copy, into, f);
      const kept = sideOf(f.data === null ? null : Buffer.from(f.data, 'base64'));
      return {
        path: path.relative(copy.dir, f.path),
        state: await stateOf({ ...f, path: abs }),
        now: () => diskSide(abs),
        copy: async () => kept,
        before: () => committedSide(into, path.relative(into, abs), kept),
      };
    },
  );
  const row = await chatRow(owner, id, copy);
  const base = { op: 'kept_copy' as const, owner, copy: id };
  return {
    ...row,
    where,
    files,
    lost: files.filter((f) => f.state !== 'there').length,
    bring: async (paths, over) => {
      await mkdir(into, { recursive: true });
      return ask({ ...base, act: 'back', into, paths, over, title: row.title });
    },
    remove: () => ask({ ...base, act: 'remove' }),
  };
}

async function openStashed(cwd: string, hash: string): Promise<Open> {
  const entry = (await stashList(cwd)).find((s) => s.hash === hash);
  if (!entry) throw new Error('That copy is gone');
  const root = await rootOf(cwd);
  const { files, lost } = await openStash(root, hash);
  const { hash: _, ...row } = entry;
  return {
    id: `stash:${hash}`,
    ...row,
    lost,
    files,
    bring: async (paths, over) => {
      const some = files.filter((f) => paths.includes(f.path));
      const changed = some.filter((f) => f.state === 'changed').map((f) => f.path);
      if (changed.some((p) => !over.includes(p))) return { changed };
      return bringStashBack(
        root,
        entry,
        some.filter((f) => f.state !== 'there'),
      );
    },
    remove: () => dropHash(root, hash),
  };
}

const ID = /^(undo|chat|stash):([\w./-]+)$/;

// Refuses an id that is not a copy of the project `cwd` is in.
function open(cwd: string, id: string, ask: AskHost) {
  const [, kind, name] = ID.exec(id) ?? [];
  if (kind === 'undo') return openUndo(cwd, name);
  if (kind === 'chat') return openChat(cwd, name, ask);
  if (kind === 'stash') return openStashed(cwd, name);
  throw new Error('That is not a kept copy');
}

export async function keptCopy(cwd: string, id: string, ask: AskHost): Promise<KeptCopyPage> {
  const { bring: _bring, remove: _remove, files, ...page } = await open(cwd, id, ask);
  return { ...page, files: await eachOf(files, countsOf) };
}

export async function keptCopyFile(cwd: string, id: string, file: string, ask: AskHost) {
  const found = (await open(cwd, id, ask)).files.find((f) => f.path === file);
  if (!found) throw new Error(`${file} is not in that copy`);
  return textsOf(found);
}

const strings = (v: unknown) => (Array.isArray(v) ? v.map(String) : undefined);

export async function bringCopyBack(cwd: string, body: Record<string, unknown>, ask: AskHost) {
  const copy = await open(cwd, String(body.id ?? ''), ask);
  const all = copy.files.map((f) => f.path);
  const paths = strings(body.paths) ?? all;
  const missing = paths.find((p) => !all.includes(p));
  if (missing !== undefined) throw new Error(`${NOT_BACK}. ${missing} is not in that copy`);
  const back = await copy.bring(paths, strings(body.over) ?? []).catch((err) => {
    const why = errText(err);
    throw new Error(why.startsWith(NOT_BACK) ? why : `${NOT_BACK}. ${why}`);
  });
  return { ok: true, ...back };
}

export async function removeCopy(cwd: string, id: string, ask: AskHost) {
  await (await open(cwd, id, ask)).remove();
  return { ok: true };
}
