// Checks a sketch and saves a picture of each of its states, in light and dark:
//   bun scripts/sketch.ts <file>.sketch.json
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { isDrawn, picturesOf } from '../server/src/sketch/pictures.js';

const file = process.argv[2];
if (!file || !isDrawn(file)) {
  console.error('Usage: bun scripts/sketch.ts <file>.sketch.json');
  process.exit(1);
}
try {
  const { pictures } = await picturesOf(path.resolve(file), readFileSync(file));
  for (const p of pictures) console.log(p.file);
} catch (err) {
  console.error(err instanceof Error ? err.message : err);
  process.exit(1);
}
