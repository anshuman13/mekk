import os from 'node:os';
import path from 'node:path';
import { DEFAULT_QUIET, type Quiet, quietShape } from '../quiet.js';
import { jsonFile, readJsonSync } from './json.js';

// The hours of the quiet nights on this Mac. The server, the agent host and Mordin read them on each use, and only the
// server writes them.
const FILE = path.join(os.homedir(), '.mekk/quiet.json');

export function readQuiet(file = FILE): Quiet {
  const saved = quietShape.safeParse(readJsonSync<unknown>(file, null));
  return saved.success ? saved.data : DEFAULT_QUIET;
}

// Takes the hours only when they are newer than those it has. True when it did.
export async function takeQuiet(q: Quiet, file = FILE) {
  let taken = false;
  await jsonFile<unknown>(file, null).update((cur) => {
    taken = q.at > readQuiet(file).at;
    return taken ? q : cur;
  });
  return taken;
}

// A change made here. Its time is always later than the known one, so a clock that is behind can't lose it.
export async function changeQuiet(hours: Omit<Quiet, 'at'>, now = Date.now(), file = FILE) {
  const saved = await jsonFile<unknown>(file, null).update(() => ({
    ...hours,
    at: Math.max(now, readQuiet(file).at + 1),
  }));
  return saved as Quiet;
}
