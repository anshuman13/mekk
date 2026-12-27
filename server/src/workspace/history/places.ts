// A stopped merge, solved place by place: the lines of both sides for each place of a file, and which of them you keep.
// The choices stand beside the merge until its end, so nothing is written before you finish it and both apps show the same.
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { z } from 'zod';
import { BadRequest } from '../../../../shared/node/http.js';
import { readJson, writeJson } from '../../../../shared/node/json.js';
import type { ConflictFile, ConflictPart, ConflictSide, ConflictState } from '../../../../shared/protocol.js';
import { safeResolve } from '../paths.js';
import type { Body } from './actionArgs.js';
import { git, LITERAL } from './gitExec.js';
import { operation, operationNames } from './graph.js';
import { guardedGit } from './guard.js';

const SIDES = ['ours', 'theirs', 'both'] as const;
type Whole = Exclude<ConflictSide, 'both'>;

type Text = { lines: string[] };
type Place = { ours: string[]; theirs: string[] };
export type Piece = Text | Place;
const isPlace = (p: Piece): p is Place => 'ours' in p;

type Part = 'ours' | 'base' | 'theirs';
// The part of a place each mark ends, and the one that begins there. A place without a base goes from yours to theirs.
const STEPS: { letter: string; after: (Part | '')[]; to: Part | '' }[] = [
  { letter: '<', after: [''], to: 'ours' },
  { letter: '|', after: ['ours'], to: 'base' },
  { letter: '=', after: ['ours', 'base'], to: 'theirs' },
  { letter: '>', after: ['theirs'], to: '' },
];

// The text as its places and what stands between them. None when the marks do not fit together, as in a text that only
// has something like them.
export function placesOf(text: string, size = 7): Piece[] | null {
  const steps = STEPS.map((s) => ({ ...s, mark: new RegExp(`^\\${s.letter}{${size}}(?=\\s|$)`) }));
  const out: Piece[] = [];
  let part: Part | '' = '';
  let now: Record<Part | '', string[]> = { '': [], ours: [], base: [], theirs: [] };
  const flush = () => {
    if (now['']?.length) out.push({ lines: now[''] });
    now = { '': [], ours: [], base: [], theirs: [] };
  };
  for (const line of text.split('\n')) {
    // A line of = alone is a heading in Markdown, so outside a place it is text.
    const step = steps.find((s) => s.mark.test(line) && (part || s.letter !== '=') && (part || s.letter !== '|'));
    if (!step) now[part].push(line);
    else if (!step.after.includes(part)) return null;
    else {
      if (step.letter === '<') flush();
      if (step.letter === '>') {
        out.push({ ours: now.ours, theirs: now.theirs });
        now = { '': [], ours: [], base: [], theirs: [] };
      }
      part = step.to;
    }
  }
  if (part) return null;
  flush();
  return out;
}

const chosen = (p: Place, side: ConflictSide) =>
  side === 'both' ? [...p.ours, ...p.theirs] : side === 'ours' ? p.ours : p.theirs;

// The text with the chosen side in each place. Every place needs a choice.
export function solved(pieces: Piece[], picks: (ConflictSide | undefined)[]) {
  let n = 0;
  const lines = pieces.flatMap((p) => {
    if (!isPlace(p)) return p.lines;
    const side = picks[n++];
    if (!side) throw new Error('Choose for every place first');
    return chosen(p, side);
  });
  return lines.join('\n');
}

const hashOf = (text: string) => createHash('sha1').update(text).digest('hex');

type Picks = { hash: string; places: Record<string, ConflictSide>; whole?: Whole };
// By file. head is the commit that is merged in, so the choices of an earlier merge are not taken for this one.
type Kept = { head: string; files: Record<string, Picks> };

const gitPath = async (cwd: string, name: string) =>
  path.resolve(cwd, (await git(cwd, ['rev-parse', '--git-path', name])).trim());
const headOf = async (cwd: string) => (await git(cwd, ['rev-parse', '--verify', '-q', 'MERGE_HEAD'], [0, 1])).trim();

async function kept(cwd: string): Promise<Kept> {
  const head = await headOf(cwd);
  const all = await readJson<Kept>(await gitPath(cwd, 'mekk-places.json'), { head, files: {} });
  return all.head === head ? all : { head, files: {} };
}

type Torn = { file: string; stages: Set<string> };

// The files git waits for, named from the chat's folder.
async function tornFiles(cwd: string): Promise<Torn[]> {
  const root = (await git(cwd, ['rev-parse', '--show-toplevel'])).replace(/\n$/, '');
  const out = await git(root, ['ls-files', '-u', '-z']);
  const all = new Map<string, Set<string>>();
  for (const row of out.split('\0').filter(Boolean)) {
    const [facts, name] = row.split('\t');
    const file = path.relative(cwd, path.join(root, name));
    all.set(file, (all.get(file) ?? new Set()).add(facts.split(' ')[2]));
  }
  return [...all].map(([file, stages]) => ({ file, stages }));
}

const inside = (t: Torn) => !t.file.startsWith('..');

async function names(cwd: string) {
  const [branch, { branch: other = 'the other side' }] = await Promise.all([
    git(cwd, ['branch', '--show-current']),
    operationNames(cwd, 'merge'),
  ]);
  return { ours: branch.trim() || 'this branch', theirs: other.replace(/^origin\//, '') };
}

async function markSize(cwd: string, file: string) {
  const out = await git(cwd, ['check-attr', '-z', 'conflict-marker-size', '--', file], [0], LITERAL);
  return Number(out.split('\0')[2]) || 7;
}

const isBinary = (text: Buffer) => text.subarray(0, 8000).includes(0);

type Look = Pick<ConflictFile, 'kind' | 'hash' | 'gone'> & { pieces: Piece[] };

async function look(cwd: string, { file, stages }: Torn): Promise<Look> {
  const full = path.join(cwd, file);
  const gone = stages.has('2') ? (stages.has('3') ? undefined : 'theirs') : 'ours';
  const raw = existsSync(full) ? readFileSync(full) : Buffer.alloc(0);
  const hash = hashOf(raw.toString('latin1'));
  const whole = { kind: 'whole' as const, hash, pieces: [], ...(gone && { gone: gone as Whole }) };
  if (gone || isBinary(raw)) return whole;
  const pieces = placesOf(raw.toString('utf8'), await markSize(cwd, file));
  if (!pieces) return { kind: 'odd', hash, pieces: [] };
  return { kind: pieces.some(isPlace) ? 'places' : 'edited', hash, pieces };
}

const picksFor = (all: Kept, file: string, hash: string): Picks => {
  const hit = all.files[file];
  return hit?.hash === hash ? hit : { hash, places: {} };
};

function partsOf(pieces: Piece[], picks: Picks): ConflictPart[] {
  let [at, n] = [1, 0];
  return pieces.map((p) => {
    const from = at;
    if (!isPlace(p)) {
      at += p.lines.length;
      return { lines: p.lines, at: from };
    }
    const place = n++;
    const pick = picks.places[place];
    at += pick ? chosen(p, pick).length : Math.max(p.ours.length, p.theirs.length);
    return { place, ours: p.ours, theirs: p.theirs, at: from, ...(pick && { pick }) };
  });
}

const count = (l: Look) => (l.kind === 'places' ? l.pieces.filter(isPlace).length : l.kind === 'edited' ? 0 : 1);

function leftOf(l: Look, picks: Picks) {
  if (l.kind === 'edited') return 0;
  if (l.kind === 'whole') return picks.whole ? 0 : 1;
  if (l.kind === 'odd') return 1;
  return l.pieces.filter(isPlace).filter((_, i) => !picks.places[i]).length;
}

async function onlyMerge(cwd: string) {
  const op = await operation(cwd);
  // A rebase and its like swap the two sides, so "yours" would be the other one's.
  if (op !== 'merge')
    throw new BadRequest(op ? 'Only the places of a merge can be chosen here' : 'No merge is stopped');
}

// GET /api/git/conflicts
export async function conflictState(cwd: string): Promise<ConflictState> {
  await onlyMerge(cwd);
  const [torn, all, both] = await Promise.all([tornFiles(cwd), kept(cwd), names(cwd)]);
  const files = await Promise.all(
    torn.filter(inside).map(async (t) => {
      const l = await look(cwd, t);
      return { path: t.file, places: count(l), left: leftOf(l, picksFor(all, t.file, l.hash)) };
    }),
  );
  return { ...both, files, outside: torn.length - files.length };
}

async function one(cwd: string, name: string) {
  const file = path.relative(cwd, safeResolve(cwd, name));
  const torn = (await tornFiles(cwd)).find((t) => t.file === file);
  if (!torn) throw new BadRequest(`${file || 'That'} has no conflicts`);
  return torn;
}

async function fileOf(cwd: string, torn: Torn): Promise<ConflictFile> {
  const [l, all, both] = await Promise.all([look(cwd, torn), kept(cwd), names(cwd)]);
  const picks = picksFor(all, torn.file, l.hash);
  const { kind, hash, gone } = l;
  const whole = kind === 'whole' && picks.whole;
  return {
    path: torn.file,
    ...both,
    hash,
    kind,
    parts: partsOf(l.pieces, picks),
    ...(gone && { gone }),
    ...(whole && { pick: whole }),
  };
}

// GET /api/git/conflict?path=
export async function conflictFile(cwd: string, q: URLSearchParams) {
  await onlyMerge(cwd);
  return fileOf(cwd, await one(cwd, q.get('path') ?? ''));
}

const PICK = z.object({
  path: z.string().min(1),
  hash: z.string().min(1),
  // None is every place of the file.
  place: z.number().int().min(0).optional(),
  // None takes the choice back.
  side: z.enum(SIDES).nullable(),
});

// One at a time, so a press on the phone and one on the Mac are both kept.
let last: Promise<unknown> = Promise.resolve();
const inTurn = <T>(run: () => Promise<T>): Promise<T> => {
  const next = last.then(run, run);
  last = next.catch(() => undefined);
  return next;
};

function picked(l: Look, picks: Picks, place: number | undefined, side: ConflictSide | null): Picks {
  if (l.kind === 'whole') {
    if (side === 'both') throw new BadRequest('This file is kept from one side');
    return { hash: l.hash, places: {}, ...(side && { whole: side }) };
  }
  if (l.kind !== 'places') throw new BadRequest('This file can only be solved in the editor');
  const n = count(l);
  if (place !== undefined && place >= n) throw new BadRequest('That place is not in the file');
  const which = place === undefined ? Array.from({ length: n }, (_, i) => String(i)) : [String(place)];
  const rest = Object.entries(picks.places).filter(([i]) => !which.includes(i));
  return { hash: l.hash, places: Object.fromEntries([...rest, ...(side ? which.map((i) => [i, side]) : [])]) };
}

// POST /api/git/pick-side answers with the file as it is then.
export function pickSide(cwd: string, body: Body) {
  const read = PICK.safeParse(body);
  if (!read.success) throw new BadRequest('It needs a file, a place and a side');
  const { path: name, hash, place, side } = read.data;
  return inTurn(async () => {
    await onlyMerge(cwd);
    const torn = await one(cwd, name);
    const l = await look(cwd, torn);
    if (l.hash !== hash) throw new Error(`${torn.file} changed since you opened it. Look at it again`);
    const all = await kept(cwd);
    const picks = picksFor(all, torn.file, hash);
    const next = picked(l, picks, place, side);
    all.files[torn.file] = next;
    await writeJson(await gitPath(cwd, 'mekk-places.json'), all);
    return fileOf(cwd, torn);
  });
}

type Ready = Torn & { look: Look; picks: Picks };

// Writes the chosen lines and tells git that the files are solved. Nothing is written until all of them are.
export async function solvePlaces(cwd: string) {
  await onlyMerge(cwd);
  const [torn, all] = await Promise.all([tornFiles(cwd), kept(cwd)]);
  if (!torn.every(inside))
    throw new Error('Files outside this folder are in conflict too. Solve them in a session there');
  const ready: Ready[] = await Promise.all(
    torn.map(async (t) => {
      const l = await look(cwd, t);
      return { ...t, look: l, picks: picksFor(all, t.file, l.hash) };
    }),
  );
  const open = ready.find((r) => leftOf(r.look, r.picks) > 0);
  if (open) {
    const old = all.files[open.file];
    const moved = old && old.hash !== open.look.hash;
    throw new Error(
      moved ? `${open.file} changed since you chose. Look at it again` : `Choose for every place of ${open.file} first`,
    );
  }
  for (const r of ready) await write(cwd, r);
}

async function write(cwd: string, { file, stages, look: l, picks }: Ready) {
  const run = (args: string[]) => guardedGit(cwd, args, undefined, LITERAL);
  if (l.kind === 'places') {
    // An agent or the editor can have written to it since.
    const now = hashOf(readFileSync(path.join(cwd, file)).toString('latin1'));
    if (now !== l.hash) throw new Error(`${file} changed since you chose. Look at it again`);
    const places = l.pieces.filter(isPlace).map((_, i) => picks.places[i]);
    writeFileSync(path.join(cwd, file), solved(l.pieces, places));
  }
  if (l.kind === 'whole') {
    const side = picks.whole === 'ours' ? '2' : '3';
    if (!stages.has(side)) return run(['rm', '-q', '--', file]);
    await run(['checkout', `--${picks.whole}`, '--', file]);
  }
  return run(['add', '--', file]);
}
