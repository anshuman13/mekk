import { randomUUID } from 'node:crypto';
import { existsSync, readdirSync, rmSync, statSync } from 'node:fs';
import path from 'node:path';
import { readJsonSync, writeJsonSync } from '../../../../shared/node/json.js';
import { DAY } from '../../../../shared/time.js';
import { STATE_DIR } from '../../config.js';
import { log } from '../../log.js';
import type { Undone } from '../../../../shared/protocol.js';
import { dropOldCopies, type Home, homeOf, keepingText, projectOf, refuseOutside } from '../undone.js';
import { type KeptFile, hashOf, keepFile, putBack, stateOf, untouched } from './files.js';

// The files of one undo as they were before it. at: when it was last added to. A file that came back stays in it, so that
// its chat learns of it when it opens.
export type ChatCopy = Home & { at: number; dir: string; files: ChatFile[] };
type ChatFile = KeptFile & { back?: true };

const KEPT_MS = 7 * DAY;
const DIR = path.join(STATE_DIR, 'undone');
const BACK = 'back-';
// A copy of what going back in a chat took away.
export const wentBack = (id: string) => id.startsWith(BACK);
const fileOf = (owner: string, id: string) => path.join(DIR, owner, `${id}.json`);

export const tooOld = (at: number) => Date.now() - at > KEPT_MS;

const allBack = async (files: KeptFile[]) => {
  for (const f of files) await putBack(f);
};

// Where a file goes when its folder is gone: the same place in `into`. One outside that folder only has its own place.
export function placeIn(copy: ChatCopy, into: string, f: KeptFile) {
  const rel = path.relative(copy.dir, f.path);
  return rel.startsWith('..') ? f.path : path.resolve(into, rel);
}

// Copies of files from before their changes were undone, kept for 7 days. The owner is the session of the chat, so
// they go with it. Anything else that discards changes can keep its copies here under an owner of its own.
export const undone = {
  read(owner: string, id: string) {
    const kept = readJsonSync<ChatCopy | null>(fileOf(owner, id), null);
    return kept && !tooOld(kept.at) ? kept : null;
  },

  // Called before `file` changes back. What it returns is called after, with whether it did. A file that is undone in
  // parts keeps its first copy, and one changed in between counts as changed since.
  async keep(owner: string, id: string, dir: string, file: string) {
    const kept = undone.read(owner, id) ?? { at: 0, dir, ...(await homeOf(dir)), files: [] };
    // One that came back and changes again is a new copy.
    kept.files = kept.files.filter((f) => !(f.back && f.path === file));
    const old = kept.files.find((f) => f.path === file);
    const now = old ?? (await keepFile(file));
    const follows = !old || (await hashOf(file)) === old.left;
    const { at } = kept;
    if (!old) kept.files.push(now);
    kept.at = Date.now();
    writeJsonSync(fileOf(owner, id), kept);
    return async (changed: boolean) => {
      if (changed && follows) now.left = await hashOf(file);
      if (!changed) {
        kept.at = at;
        if (!old) kept.files.pop();
      }
      if (kept.files.length) writeJsonSync(fileOf(owner, id), kept);
      else undone.drop(owner, id);
    };
  },

  // The files a chat changed back when it went to an earlier message.
  add(owner: string, copy: Omit<ChatCopy, 'at'>) {
    writeJsonSync(fileOf(owner, `${BACK}${randomUUID()}`), { ...copy, at: Date.now() });
  },

  // The files, from the folder, that are no longer as the undo left them.
  async changed({ dir, files }: ChatCopy) {
    const out = files.filter((f) => !f.back);
    const same = await Promise.all(out.map(untouched));
    return out.filter((_, i) => !same[i]).map((f) => path.relative(dir, f.path));
  },

  // All files back, or none when one fails. Answers with their names.
  async putBack(owner: string, id: string, kept: ChatCopy, title: string, own: boolean) {
    const files = kept.files.filter((f) => !f.back);
    const names = files.map((f) => path.relative(kept.dir, f.path));
    await keepingText(kept.dir, names, () => allBack(files), { own, was: { title } });
    undone.drop(owner, id);
    return names;
  },

  // Brings one file back: whole, or as `part` makes it from the copy, which then stays for what is still undone.
  async redo(owner: string, id: string, kept: ChatCopy, rel: string, part: ((all: string) => string) | null) {
    const file = kept.files.find((f) => !f.back && path.relative(kept.dir, f.path) === rel);
    if (!file) throw new Error('The copy of this change is gone');
    if (!(await untouched(file))) throw new Error(`Changed since you undid it: ${rel}`);
    const text = part?.(Buffer.from(file.data ?? '', 'base64').toString('utf8'));
    const now = text === undefined ? file : { ...file, data: Buffer.from(text).toString('base64') };
    await keepingText(kept.dir, [rel], () => putBack(now), { own: false });
    if (part) file.left = await hashOf(file.path);
    else kept.files = kept.files.filter((f) => f !== file);
    if (kept.files.some((f) => !f.back)) writeJsonSync(fileOf(owner, id), kept);
    else undone.drop(owner, id);
  },

  // Puts files back into `into`, for Kept copies. `over` are the changed ones you chose. The copy keeps the note of what
  // came back until it is too old.
  async bring(owner: string, id: string, into: string, names: string[], over: string[], title: string) {
    const kept = undone.read(owner, id);
    const files = kept?.files.filter((f) => !f.back && names.includes(path.relative(kept.dir, f.path))) ?? [];
    if (!kept || !files.length || files.length < names.length) throw new Error('That copy is gone');
    const to = files.map((f) => ({ ...f, path: placeIn(kept, into, f) }));
    const paths = to.map((f) => path.relative(into, f.path));
    await refuseOutside(into, paths);
    const states = await Promise.all(to.map(stateOf));
    const changed = files.map((f) => path.relative(kept.dir, f.path)).filter((_, i) => states[i] === 'changed');
    if (changed.some((p) => !over.includes(p))) return { changed };
    const r = await keepingText(into, paths, () => allBack(to), { own: changed.length > 0, was: { title } });
    for (const f of files) f.back = true;
    writeJsonSync(fileOf(owner, id), kept);
    return r as { undone?: Undone };
  },

  drop: (owner: string, id: string) => rmSync(fileOf(owner, id), { force: true }),

  forget(owners: string[]) {
    for (const owner of owners) rmSync(path.join(DIR, owner), { recursive: true, force: true });
  },

  // Those of a project, with the chat and the id of each.
  async list(repo: string) {
    const found: { owner: string; id: string; copy: ChatCopy }[] = [];
    for (const { owner, id } of chatFiles()) {
      const copy = undone.read(owner, id);
      if (!copy?.files.some((f) => !f.back)) continue;
      const own = copy.repo ?? (existsSync(copy.dir) ? await projectOf(copy.dir) : '');
      if (own === repo) found.push({ owner, id, copy });
    }
    return found;
  },

  prune() {
    for (const { owner, id } of chatFiles()) {
      const file = fileOf(owner, id);
      if (tooOld(statSync(file, { throwIfNoEntry: false })?.mtimeMs ?? Date.now())) rmSync(file, { force: true });
    }
  },
};

// The copies of undone.ts beside them have a `copy.json` and go by their own time: the texts in them can be older.
function chatFiles() {
  if (!existsSync(DIR)) return [];
  return readdirSync(DIR, { withFileTypes: true })
    .filter((d) => d.isDirectory())
    .flatMap((d) => {
      const names = readdirSync(path.join(DIR, d.name));
      if (names.includes('copy.json')) return [];
      return names.filter((n) => n.endsWith('.json')).map((n) => ({ owner: d.name, id: n.slice(0, -5) }));
    });
}

// Drops the copies that are too old, those of ../undone.ts too, now and every 6 hours.
export function startDroppingCopies() {
  const drop = () => {
    undone.prune();
    void dropOldCopies().catch((err) => log('git', 'could not remove old copies', err));
  };
  drop();
  setInterval(drop, 6 * 60 * 60_000).unref();
}
