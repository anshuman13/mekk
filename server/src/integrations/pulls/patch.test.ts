import { expect, it } from 'bun:test';
import { cutPatch, filesOf, hashOf, patchLines, splitPatch } from './patch.js';

const file = (name: string, hunk: string) =>
  `diff --git a/${name} b/${name}\nindex 1..2 100644\n--- a/${name}\n+++ b/${name}\n${hunk}\n`;
const CHANGE = ' one\n-two\n+three';

it('keeps the hash when only the numbers of the lines move', () => {
  const at = (n: string, rest = CHANGE) => hashOf(file('a.ts', `@@ -${n} +${n} @@ fn\n${rest}`));
  expect(at('1,2')).toBe(at('40,2'));
  expect(at('1,2')).not.toBe(at('1,2', ' one\n-two\n+four'));
  const picture = (id: string) => hashOf(`diff --git a/x.png b/x.png\nindex ${id}\nBinary files differ\n`);
  expect(picture('1..2')).not.toBe(picture('1..3'));
});

it('names files with spaces, other letters, a new name and no lines', () => {
  const diff = [
    file('a b.ts', '@@ -1 +1 @@\n+x').replace(/(--- a.*|\+\+\+ b.*)/g, '$1\t'),
    'diff --git "a/bl\\303\\245.ts" "b/bl\\303\\245.ts"\n--- "a/bl\\303\\245.ts"\n+++ "b/bl\\303\\245.ts"\n@@ -1 +1 @@\n-x\n',
    'diff --git a/old.ts b/new.ts\nsimilarity index 100%\nrename from old.ts\nrename to new.ts\n',
    'diff --git a/pic a.png b/pic a.png\nindex 1..2\nBinary files a/pic a.png and b/pic a.png differ\n',
  ].join('');
  expect(filesOf(splitPatch(diff))).toEqual([
    { path: 'a b.ts', additions: 1, deletions: 0 },
    { path: 'blå.ts', additions: 0, deletions: 1 },
    { path: 'new.ts', additions: 0, deletions: 0 },
    { path: 'pic a.png', additions: 0, deletions: 0 },
  ]);
});

it('cuts at the end of a line and says what is missing, also of a file that is missing whole', () => {
  const long = Array.from({ length: 10 }, (_, i) => `+line ${i}`).join('\n');
  const patches = splitPatch(
    file('a.ts', `@@ -1 +1 @@\n${CHANGE}`) +
      file('b.ts', `@@ -0,0 +1,10 @@\n${long}`) +
      file('c.ts', '@@ -1 +1 @@\n+x'),
  );
  const { diff, parts } = cutPatch(patches, 7);
  expect(diff.endsWith('+line 2\n+line 3\n')).toBe(true);
  expect([...parts]).toEqual([
    ['b.ts', { lines: 10, shown: 4 }],
    ['c.ts', { lines: 1, shown: 0 }],
  ]);
  const inChars = cutPatch(patches, 100, diff.length + 3).diff;
  expect(inChars).toBe(diff);
  expect(cutPatch(patches).parts.size).toBe(0);
});

it('numbers the lines of both sides', () => {
  expect(patchLines(file('a.ts', `@@ -5,2 +9,2 @@\n${CHANGE}`))).toEqual([
    { side: 'LEFT', line: 5, text: 'one' },
    { side: 'RIGHT', line: 9, text: 'one' },
    { side: 'LEFT', line: 6, text: 'two' },
    { side: 'RIGHT', line: 10, text: 'three' },
  ]);
});
