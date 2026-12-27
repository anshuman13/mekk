import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { partsIndex } from './partsIndex.js';

// What an agent reads only when it needs it, so it is no part of every chat. Written at each start of the server, with
// the command of this copy of Mekk in it.

const at = (name: string) => path.join(os.homedir(), '.mekk', `${name}-guide.md`);

export const SKETCH_GUIDE = at('sketch');
export const BUILD_GUIDE = at('build');
const PARTS = { desktop: at('desktop-parts'), phone: at('phone-parts') };
export const READ_SKETCH_GUIDE = `Sketch with the skill in ${SKETCH_GUIDE}: read it first and follow its steps.`;

export const CHECK = `bun ${path.resolve(import.meta.dir, '../../../scripts/sketch.ts')}`;

const textOf = (name: string) =>
  readFileSync(path.join(import.meta.dir, `${name}.md`), 'utf8')
    .replaceAll('{command}', CHECK)
    .replaceAll('{sketch-guide}', SKETCH_GUIDE)
    .replaceAll('{desktop-parts}', PARTS.desktop)
    .replaceAll('{phone-parts}', PARTS.phone);

// For an agent that always sketches, so it has the skill without reading a file.
export const sketchSkill = () => textOf('sketch').trim();

export function writeGuides() {
  for (const [name, file] of [
    ['sketch', SKETCH_GUIDE],
    ['build', BUILD_GUIDE],
  ]) {
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, textOf(name));
  }
  for (const app of ['desktop', 'phone'] as const) writeFileSync(PARTS[app], partsIndex(app));
}
