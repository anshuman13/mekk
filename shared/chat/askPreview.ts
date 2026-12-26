import { lineDiff } from '../text/lineDiff';

// What a permission asks for, as a notification shows it, and whether all of it is there: only then may Allow stand
// under it. The phone has the same in app/NoticeActions.kt; shared/fixtures/ask-preview.json holds the cases of both.

// title says what it does, empty for a command. complete: nothing is cut, missing or unreadable.
export type AskPreview = { title: string; detail: string; complete: boolean };
// The rows an open notification has, and about the characters in one. A longer line wraps, wide letters take two places.
export type Room = { rows: number; width: number };
type Input = Record<string, unknown>;
type FileEdit = { path: string; mark: string; to: string; old: string; new: string; all: boolean };

export const OPEN_FOR_ALL = 'Open to see all of it';
const EDIT_CHARS = 100;
const WIDE_FROM = 0x2e80;
// What the agent says about its own request, and how long it may take: not part of what is allowed.
const SAID_BESIDE = ['description', 'prompt', 'timeout'];
// Characters that can hide or reorder the text around them.
const HIDING = /[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]/u;

const text = (input: Input, key: string) => (typeof input[key] === 'string' ? (input[key] as string) : '');
const shown = (v: unknown) => (typeof v === 'string' ? v : JSON.stringify(v));
const inputLine = (input: Input, key: string) => `${key}: ${shown(input[key])}`.trimEnd();
const linesOf = (s: string) => s.split(/\r\n|\n|\r/);
const hides = (line: string) => HIDING.test(line.replaceAll('\t', ''));

const units = (line: string) => Array.from({ length: line.length }, (_, i) => line.charCodeAt(i));
const widthOf = (unit: number) => (unit >= WIDE_FROM ? 2 : 1);
const rowsOf = (line: string, width: number) =>
  Math.max(1, Math.ceil(units(line).reduce((n, u) => n + widthOf(u), 0) / width));
const allRows = (lines: string[], width: number) => lines.reduce((n, l) => n + rowsOf(l, width), 0);
const fits = (lines: string[], room: Room) => allRows(lines, room.width) <= room.rows && !lines.some(hides);

export function askPreview({ toolName, input }: { toolName: string; input: Input }, room: Room): AskPreview {
  if (toolName === 'Edit' || toolName === 'Write' || toolName === 'MultiEdit')
    return editPreview(toolName, input, room);
  if (toolName === 'Bash') return mainInput(input, '', 'command', room);
  if (toolName === 'WebFetch') return mainInput(input, 'Open a web page', 'url', room);
  if (toolName === 'WebSearch') return mainInput(input, 'Search the web', 'query', room);
  const keys = Object.keys(input);
  const known = toolName.trim() !== '' && keys.some((k) => shown(input[k]).trim() !== '');
  return textPreview(
    toolName,
    keys.map((k) => inputLine(input, k)),
    known,
    room,
  );
}

function mainInput(input: Input, title: string, key: string, room: Room) {
  const main = text(input, key).replace(/^\n+|\n+$/g, '');
  const others = Object.keys(input).filter((k) => k !== key && !SAID_BESIDE.includes(k));
  return textPreview(title, [main, ...others.map((k) => inputLine(input, k))], main.trim() !== '', room);
}

function textPreview(title: string, parts: string[], known: boolean, room: Room): AskPreview {
  const lines = parts.filter((p) => p.trim()).flatMap(linesOf);
  const left = { ...room, rows: room.rows - (title ? rowsOf(title, room.width) : 0) };
  const complete = known && fits(lines, left) && !hides(title);
  const kept = complete ? lines : [...cutLines(lines, { ...left, rows: left.rows - 1 }), OPEN_FOR_ALL];
  return { title, detail: kept.join('\n'), complete };
}

// The lines that fit, the last of them cut where the room ends.
function cutLines(lines: string[], { rows, width }: Room) {
  let room = rows;
  return lines.flatMap((line) => {
    const left = room;
    room -= rowsOf(line, width);
    if (left <= 0) return [];
    if (room >= 0) return [line];
    let used = 0;
    let end = 0;
    for (const u of units(line)) {
      if (used + widthOf(u) >= left * width) break;
      used += widthOf(u);
      end++;
    }
    return [`${line.slice(0, end)}…`];
  });
}

const isObject = (v: unknown): v is Input => typeof v === 'object' && v !== null && !Array.isArray(v);
const editsIn = (tool: string, input: Input): unknown[] =>
  tool !== 'MultiEdit' ? [input] : Array.isArray(input.edits) ? input.edits : [];

// One per edit of the request. An edit without a path is of the request's.
export function editFiles(tool: string, input: Input): FileEdit[] {
  return editsIn(tool, input)
    .filter(isObject)
    .map((e) => {
      const to = text(e, 'move_path');
      const kind = text(e, 'kind');
      return {
        path: text(e, 'file_path') || text(input, 'file_path'),
        mark: kind === 'add' ? 'New' : kind === 'delete' ? 'Deleted' : to ? 'Moved to' : '',
        to,
        old: text(e, 'old_string'),
        new: text(e, tool === 'Write' ? 'content' : 'new_string'),
        all: e.replace_all === true,
      };
    });
}

const titleOf = (e: FileEdit) =>
  [e.path, `${e.mark} ${e.to}`.trim(), e.all ? 'every match' : ''].filter(Boolean).join(' · ');
const baseName = (p: string) => p.slice(p.lastIndexOf('/') + 1);

// Several edits of one file as one, which says "every match" when one of them does.
function perFile(edits: FileEdit[]) {
  const files = new Map<string, FileEdit>();
  for (const e of edits) {
    const key = JSON.stringify([e.path, e.mark, e.to]);
    const was = files.get(key);
    files.set(key, was ? { ...was, all: was.all || e.all } : e);
  }
  return [...files.values()];
}

// The name in the title of a request for one file; where it moves stands in the text.
function oneName([first]: FileEdit[]) {
  if (!first) return undefined;
  return titleOf({ ...first, path: baseName(first.path), mark: first.mark === 'Moved to' ? '' : first.mark, to: '' });
}

// Each file once, without the folders they all share, so files with the same name can be told apart.
function shortNames(edits: FileEdit[]) {
  const folders = edits.flatMap((e) => [e.path, e.to].filter(Boolean)).map((p) => p.split('/').slice(0, -1));
  let shared = folders[0]?.length ?? 0;
  for (const f of folders) while (f.slice(0, shared).join('/') !== folders[0].slice(0, shared).join('/')) shared--;
  const short = (p: string) => p.split('/').slice(shared).join('/');
  return perFile(edits).map((e) => titleOf({ ...e, path: short(e.path), to: short(e.to) }));
}

function editLines(names: string[], changed: string[], { rows, width }: Room) {
  const left = rows - allRows(names, width);
  if (left >= 0) return [...names, ...changed.slice(0, left).map((l) => l.slice(0, EDIT_CHARS + 1))];
  let used = 0;
  const some: string[] = [];
  for (const name of names) {
    if (used + rowsOf(name, width) >= rows) break;
    used += rowsOf(name, width);
    some.push(name);
  }
  const more = names.length - some.length;
  return [...some, `and ${more} more ${more === 1 ? 'file' : 'files'}`];
}

// Every file by name, then the changed lines that still fit.
function editPreview(tool: string, input: Input, whole: Room): AskPreview {
  const edits = editFiles(tool, input);
  const room = { ...whole, rows: whole.rows - 1 };
  const changed = edits.flatMap((e) => lineDiff(e.old, e.new).filter(([mark]) => mark !== ' '));
  const count = (mark: string) => changed.filter(([m]) => m === mark).length;
  const counts = `+${count('+')} -${count('-')}`;
  const names = shortNames(edits);
  const one = oneName(perFile(edits)) ?? baseName(text(input, 'file_path'));
  const title = names.length > 1 ? `Change ${names.length} files ${counts}` : `${tool} ${one} ${counts}`;
  const listed = names.length > 1 || edits.some((e) => e.to) ? names : [];
  const marked = changed.map(([mark, line]) => mark + line);
  const all = [...listed, ...marked];
  const lines = editLines(listed, marked, room);
  const named = listed.length > 0 || fits([title], { ...whole, rows: 1 });
  // Every edit names its file and says what happens to it.
  const readable =
    edits.length > 0 &&
    edits.length === editsIn(tool, input).length &&
    edits.every((e) => e.path.trim() && (e.mark || e.old !== e.new));
  const complete = named && readable && lines.join('\n') === all.join('\n') && fits(all, room);
  return { title, detail: lines.join('\n') || (complete ? '' : OPEN_FOR_ALL), complete };
}
