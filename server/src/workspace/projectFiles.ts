import { existsSync } from 'node:fs';
import path from 'node:path';
import type { FileHit } from '../../../shared/protocol.js';
import { listAll } from '../agent/allChats.js';
import { cached } from '../cached.js';
import { mainCheckout } from './checkout.js';
import { allowedFolder, isAskFolder, listFiles } from './files.js';

// Files by name in every project the user has sessions in. The lists are kept while somebody types, so a letter reads
// no folder, and a list that is a minute old is read again behind the answer.

const MOST_FOUND = 20;
const FRESH_MS = 60_000;
const KEPT_MS = 5 * 60_000;

type Listed = { dir: string; files: string[] };

const projectOf = (dir: string) => mainCheckout(dir).catch(() => dir);
const listed = async (dir: string): Promise<Listed> => ({ dir, files: await listFiles(dir).catch(() => []) });

const projects = cached(
  async () => {
    const cwds = new Set((await listAll()).map((s) => s.cwd ?? ''));
    const here = [...cwds].filter((dir) => allowedFolder(dir) && !isAskFolder(dir) && existsSync(dir));
    return Promise.all([...new Set(await Promise.all(here.map(projectOf)))].map(listed));
  },
  FRESH_MS,
  true,
);

// The folder of the open session, which can be a worktree of its project.
let open: { dir: string; get: () => Promise<Listed> } | undefined;
const openFolder = (dir: string) => {
  if (open?.dir !== dir) open = { dir, get: cached(() => listed(dir), FRESH_MS, true) };
  return open.get();
};

let ends: Timer | undefined;
function keep() {
  clearTimeout(ends);
  ends = setTimeout(() => {
    projects.clear();
    open = undefined;
  }, KEPT_MS);
  ends.unref();
}

function rank(file: string, q: string) {
  const low = file.toLowerCase();
  if (!low.includes(q)) return -1;
  const name = low.slice(low.lastIndexOf('/') + 1);
  return name.startsWith(q) ? 0 : name.includes(q) ? 1 : 2;
}

// Names that start with the letters first, then names and folders that have them, and shorter names before longer
// ones. cwd is the open session's folder: it stands for its project, and its files come first among equals.
export async function filesNamed(typed: string, cwd: string): Promise<FileHit[]> {
  const q = typed.trim().toLowerCase();
  if (!q) return [];
  keep();
  const [own, main, all] = await Promise.all([openFolder(cwd), projectOf(cwd), projects()]);
  const found = [own, ...all.filter((p) => p.dir !== main && p.dir !== cwd)].flatMap(({ dir, files }) =>
    files.flatMap((file) => {
      const at = rank(file, q);
      return at < 0 ? [] : [{ dir, file, at, name: path.basename(file).length }];
    }),
  );
  const behind = (dir: string) => Number(dir !== cwd);
  found.sort((a, b) => a.at - b.at || behind(a.dir) - behind(b.dir) || a.name - b.name || (a.file < b.file ? -1 : 1));
  return found.slice(0, MOST_FOUND).map(({ dir, file }) => ({
    path: file,
    project: path.basename(dir === cwd ? main : dir),
    ...(dir !== cwd && { dir }),
  }));
}
