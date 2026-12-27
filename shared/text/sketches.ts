import { MEKK_DIR, OLD_DIR } from '../workspace/mekk.js';

export const SKETCH_COMMAND = { name: 'sketch', description: 'Sketch a screen' };

// guide: the path of what an agent reads before it draws (server/src/guides/guides.ts).
export const sketchPrompt = (what: string, guide: string) =>
  `Draw a sketch of ${what.trim() || 'the screen we are discussing in this chat'} at .mekk/sketches/<short-kebab-name>.sketch.json. Read the sketching skill in ${guide} first and follow its steps. Reply with the path and one line on what it shows.`;

// Where sketches are written, newest folder first; the older ones stay readable.
export const SKETCH_DIRS = [`${MEKK_DIR}/sketches`, `${OLD_DIR}/sketches`, '.claude/sketches'];

// What the apps draw with the parts of the design system (server/src/guides/sketch.md).
export const SKETCH_FILE = '.sketch.json';

// Such a file, or a page from before there were any.
const KIND = /\.(?:html|sketch\.json)$/;

export const isSketch = (name: string) => KIND.test(name);

export const sketchTitle = (name: string) => name.replace(KIND, '');

// The new file name for what was typed; it stays the kind of file that `name` is.
export function sketchRename(input: string, name: string) {
  const title = sketchTitle(input.trim()).trim();
  const kind = KIND.exec(name)?.[0] ?? '.html';
  return !title || title.startsWith('.') || /[/\\\0]/.test(title) ? null : `${title}${kind}`;
}
