// The patch of a pull request, file by file: what changes in each one, its lines, and where a long one is cut.
import { createHash } from 'node:crypto';
import type { PullFile, PullSide } from '../../../../shared/protocol.js';
import { MAX_BRANCH_DIFF } from '../../workspace/git.js';

const MAX_LINES = 40_000;
const START = 'diff --git ';

type FilePatch = { path: string; text: string };
type PatchLine = { side: PullSide; line: number; text: string };

// Git writes a name with other letters than ASCII in quotes, as the bytes of its UTF-8.
function plainName(name: string) {
  const raw = name.replace(/\t$/, '');
  if (!raw.startsWith('"')) return raw;
  const bytes = raw
    .slice(1, -1)
    .replace(/\\([0-7]{3}|.)/g, (_, c: string) =>
      c.length === 3 ? String.fromCharCode(Number.parseInt(c, 8)) : ({ t: '\t', n: '\n' }[c] ?? c),
    );
  return Buffer.from(bytes, 'latin1').toString('utf8');
}

const inTree = (name: string) => plainName(name).replace(/^[ab]\//, '');

function pathOf(text: string) {
  const at = text.indexOf('\n@@');
  const head = (at < 0 ? text : text.slice(0, at)).split('\n');
  const after = (start: string) => head.find((l) => l.startsWith(start))?.slice(start.length);
  const to = after('rename to ') ?? after('copy to ');
  if (to) return plainName(to);
  const named = [after('+++ '), after('--- ')].find((n) => n && n !== '/dev/null');
  if (named) return inTree(named);
  // A picture or a new mode has only the first line, with the same name twice.
  const both = head[0].slice(START.length);
  return inTree(both.slice(0, (both.length - 1) / 2));
}

export function splitPatch(diff: string): FilePatch[] {
  if (!diff.startsWith(START)) return [];
  return `\n${diff}`
    .split(`\n${START}`)
    .slice(1)
    .map((rest, i, all) => {
      const text = `${START}${rest}${i < all.length - 1 ? '\n' : ''}`;
      return { path: pathOf(text), text };
    });
}

const hunksOf = (text: string) => {
  const at = text.indexOf('\n@@');
  return at < 0 ? '' : text.slice(at + 1);
};
const isLine = (l: string) => l[0] === '+' || l[0] === '-' || l[0] === ' ';
const linesOf = (text: string) =>
  hunksOf(text)
    .split('\n')
    .filter((l) => isLine(l));

export const hasLines = (text: string) => linesOf(text).length > 0;

// Without the numbers of the lines, so a change above or another base leaves a file read.
export function hashOf(text: string) {
  const hunks = hunksOf(text).replace(/^@@.*$/gm, '@@');
  return createHash('sha1')
    .update(hunks || text)
    .digest('hex')
    .slice(0, 16);
}

const count = (lines: string[], sign: string) => lines.filter((l) => l[0] === sign).length;

export function filesOf(patches: FilePatch[]): PullFile[] {
  return patches.map(({ path, text }) => {
    const lines = linesOf(text);
    return { path, additions: count(lines, '+'), deletions: count(lines, '-') };
  });
}

// The start of a file's patch with at most this many lines and characters, always whole lines.
function startOf(text: string, lines: number, chars: number) {
  const first = text.indexOf('\n@@') + 1;
  let shown = 0;
  let end = 0;
  for (let at = first; first && at < text.length; ) {
    const next = text.indexOf('\n', at) + 1 || text.length;
    const counts = isLine(text[at]);
    if (next > chars || (counts && shown === lines)) break;
    if (counts) {
      shown += 1;
      end = next;
    }
    at = next;
  }
  return { text: text.slice(0, end), shown };
}

// The first part of a very long change, and how much of each file that did not fit is in it.
export function cutPatch(patches: FilePatch[], maxLines = MAX_LINES, maxChars = MAX_BRANCH_DIFF) {
  const parts = new Map<string, { lines: number; shown: number }>();
  let lines = 0;
  let diff = '';
  let full = false;
  for (const { path, text } of patches) {
    const n = linesOf(text).length;
    if (!full && lines + n <= maxLines && diff.length + text.length <= maxChars) {
      lines += n;
      diff += text;
      continue;
    }
    const part = full ? { text: '', shown: 0 } : startOf(text, maxLines - lines, maxChars - diff.length);
    full = true;
    diff += part.text;
    parts.set(path, { lines: n, shown: part.shown });
  }
  return { diff, parts };
}

// The lines you can comment on. One that did not change counts on both sides.
export function patchLines(text: string): PatchLine[] {
  const out: PatchLine[] = [];
  let [before, after] = [0, 0];
  for (const l of hunksOf(text).split('\n')) {
    const at = /^@@ -(\d+)(?:,\d+)? \+(\d+)/.exec(l);
    if (at) [before, after] = [Number(at[1]), Number(at[2])];
    else if (isLine(l)) {
      const rest = l.slice(1);
      if (l[0] !== '+') out.push({ side: 'LEFT', line: before++, text: rest });
      if (l[0] !== '-') out.push({ side: 'RIGHT', line: after++, text: rest });
    }
  }
  return out;
}
