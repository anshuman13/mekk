import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { z } from 'zod';
import { defineTool } from './tool.js';

const MOST = 8;
const NOTE_MAX = 400;

export const explainCodeTool = defineTool({
  name: 'explain_code',
  description:
    "Explain code to the user in the file itself: Mekk marks the lines of each place, dims the rest and shows your note under them, and the user steps from one place to the next. Use it when they ask how code or a change works, why it is there, or to go through a change together. When they say 'this' or 'here', call look_at_page first: it says which file is open and what is selected. Give the places in the order to read them, each with only the few lines it is about, numbered as in the file now. The list of places shows in your answer, so write only a short summary beside it and do not repeat the notes.",
  schema: {
    places: z
      .array(
        z.object({
          path: z.string().describe("Relative to the chat's folder, or absolute"),
          from: z.number().int().positive().describe('First line'),
          to: z.number().int().positive().describe('Last line'),
          title: z.string().max(60).describe('What these lines do, in 2 to 6 words'),
          note: z.string().max(NOTE_MAX).describe('The logic in one to three plain sentences, without markdown'),
        }),
      )
      .min(1)
      .max(MOST),
  },
  async handler({ places }, { cwd, host }) {
    for (const p of places) {
      const text = await readFile(path.resolve(cwd, p.path), 'utf8').catch(() => null);
      if (text === null) throw new Error(`No file at ${path.resolve(cwd, p.path)}`);
      const lines = text.replace(/\n$/, '').split('\n').length;
      if (p.to < p.from || p.to > lines) throw new Error(`${p.path} has lines 1-${lines}, not ${p.from}-${p.to}`);
    }
    host.explainCode?.(places);
    return `The user can step through ${places.length === 1 ? 'the place' : `the ${places.length} places`} in the review`;
  },
});
