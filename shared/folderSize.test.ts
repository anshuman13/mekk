import { expect, test } from 'bun:test';
import { readdirSync } from 'node:fs';
import { join, relative } from 'node:path';

const root = join(import.meta.dir, '..');
const LIMIT = 25;
const roots = ['server/src', 'assistant/src', 'shared', 'android/app/src/main/kotlin'];

// Kotlin tests live under src/test, outside the Android root, so every .kt file there is source.
const isSource = (name: string) =>
  name.endsWith('.kt') || (/\.tsx?$/.test(name) && !/\.(test|spec)\.tsx?$/.test(name) && !name.endsWith('.d.ts'));

function counts(dir: string, out: Map<string, number>) {
  const entries = readdirSync(dir, { withFileTypes: true });
  out.set(relative(root, dir), entries.filter((e) => e.isFile() && isSource(e.name)).length);
  for (const e of entries)
    if (e.isDirectory() && e.name !== 'node_modules' && !e.name.startsWith('.')) counts(join(dir, e.name), out);
}

test(`no source folder holds more than ${LIMIT} non-test source files`, () => {
  const all = new Map<string, number>();
  for (const r of roots) counts(join(root, r), all);
  const over = [...all].filter(([, n]) => n > LIMIT).map(([dir, n]) => `${dir} (${n})`);
  expect(over).toEqual([]);
});
