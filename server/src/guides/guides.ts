import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';

// What an agent reads only when it needs it, so it is no part of every chat. Written at each start of the server, with
// the command of this copy of Mekk in it.

const at = (name: string) => path.join(os.homedir(), '.mekk', `${name}-guide.md`);

export const SKETCH_GUIDE = at('sketch');
export const BUILD_GUIDE = at('build');
export const READ_SKETCH_GUIDE = `Read ${SKETCH_GUIDE} first.`;

export const CHECK = `bun ${path.resolve(import.meta.dir, '../../../scripts/sketch.ts')}`;

export function writeGuides() {
  for (const [name, file] of [
    ['sketch', SKETCH_GUIDE],
    ['build', BUILD_GUIDE],
  ]) {
    const text = readFileSync(path.join(import.meta.dir, `${name}.md`), 'utf8');
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, text.replaceAll('{command}', CHECK).replaceAll('{sketch-guide}', SKETCH_GUIDE));
  }
}
