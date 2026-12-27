// The kept copies of the stub, in memory: four from the start, and one for each undo in git.ts. POST /stub/copies starts
// them again as
//   filled   an undo of all changes, a pull, a chat and one made in a terminal
//   changed  the same, and a file of the chat's copy has other text now
//   there    the same, and the text of the pull's copy is in the files already
//   full     as filled, and the disk has no space for the next Bring back
//   none     no copies
import type { KeptCopy, KeptCopyFile, KeptCopyPage, KeptCopyText, KeptState, Undone } from '../../shared/protocol';
import { fileDiff } from '../../shared/text/lineDiff';
import { DAY } from '../../shared/time';
import { plural } from '../../shared/util';
import { commitFiles, setText, textOf } from './project';

// after: the text the undo left.
interface Kept {
  path: string;
  text?: string;
  after?: string;
}
type Named = { title?: string; hidden?: boolean };
interface Copy extends Named {
  id: string;
  kind: KeptCopy['kind'];
  at: number;
  where?: string;
  files: Kept[];
  was?: Named;
  // Puts the git rows of these files back.
  rows?: (paths: string[]) => void;
}

const OWN = 'Your text before a copy came back';
const GONE = 'That copy is gone. Mekk keeps copies for 7 days';
const FULL =
  'Nothing was brought back. Mekk could not keep a copy of what you have now, because the disk has no space left';

let copies: Copy[] | undefined;
let full = false;
let made = 0;

const PRICES = (round: string) =>
  ['repair', 'parts', 'travel', 'pickup']
    .map((p) => `export const ${p} = (hours: number) => ${round}(hours * rates.${p});`)
    .join('\n');
const lines = (n: number, text: (i: number) => string) => Array.from({ length: n }, (_, i) => text(i)).join('\n');
// Each file as the project has it, and as the copy has it.
const SHOP: Record<string, [string, string]> = {
  'src/shop/prices.ts': [`${PRICES('')}\n`, `${PRICES('round')}\n`],
  'src/shop/invoice.ts': [
    'export function invoice(repair) {\n}\n',
    'export function invoice(repair) {\n  const total = round(repair.price);\n  return { ...repair, total };\n}\n',
  ],
  'src/shop/refund.ts': [
    'export function refund(line) {\n  return line.price * rate;\n}\n',
    'export function refund(line) {\n  return round(line.price * rate);\n}\n',
  ],
  'src/calendar/closed-days.ts': [
    'export function closedDays(year) {\n  return HOLIDAYS;\n}\nexport const none = [];\n',
    `export function closedDays(year) {\n  return HOLIDAYS.filter((d) => d.year === year);\n}\n${lines(5, (i) => `export const closed${i} = [];`)}\n`,
  ],
  'src/calendar/calendar.ts': [
    `// The calendar of a store.\n${lines(9, (i) => `week(${i});`)}\n`,
    `// The calendar of a store.\n${lines(17, (i) => `day(${i});`)}\n`,
  ],
  'src/shop/rounding.ts': ['export const step = 1;\n', 'export const step = 0.5;\n'],
};
const CHANGED = 'export function refund(line) {\n  return line.price * rate - fee;\n}\n';
const ALL = ['README.md', 'docs/release.md', 'src/config.ts', 'src/index.ts', 'src/routes.ts', 'src/session.ts'];

const shop = (folder: string) => Object.keys(SHOP).filter((p) => p.startsWith(folder));
const from = (paths: string[]): Kept[] => paths.map((path) => ({ path, text: SHOP[path][1], after: SHOP[path][0] }));

export function setCopies(state: string): boolean {
  if (!['filled', 'changed', 'there', 'full', 'none'].includes(state)) return false;
  for (const [path, [text]] of Object.entries(SHOP)) setText(path, text);
  commitFiles(Object.keys(SHOP));
  full = state === 'full';
  const now = Date.now();
  const all = ALL.map((path) => ({ path, text: `${textOf(path) ?? ''}// To do\n`, after: textOf(path) }));
  const calendar = shop('src/calendar/');
  copies = [
    { id: 'undo:c1', kind: 'undo', title: 'You undid all changes', at: now - 5 * 60_000, files: all },
    { id: 'stash:c2', kind: 'pull', title: 'Did not fit after a pull', at: now - 2 * DAY, files: from(calendar) },
    {
      id: 'chat:s1/c3',
      kind: 'chat',
      title: 'Undone in Round the prices',
      at: now - 4 * DAY,
      files: from(shop('src/shop/').slice(0, 3)),
    },
    {
      id: 'stash:c4',
      kind: 'terminal',
      title: 'Try the new rounding',
      at: now - 30 * DAY,
      files: from(['src/shop/rounding.ts']),
    },
  ];
  if (state === 'none') copies = [];
  if (state === 'changed') setText('src/shop/refund.ts', CHANGED);
  if (state === 'there') for (const p of calendar) setText(p, SHOP[p][1]);
  return true;
}

const store = () => {
  if (!copies) setCopies('filled');
  return copies ?? [];
};

const stateOf = (f: Kept): KeptState => {
  const now = textOf(f.path);
  if (now === f.text) return 'there';
  return now === f.after ? 'ready' : 'changed';
};
const find = (id: string) => {
  const copy = store().find((c) => c.id === id);
  if (!copy) throw new Error(GONE);
  return copy;
};
const fromGit = (c: Copy) => c.kind === 'pull' || c.kind === 'terminal';
const titleOf = (c: Copy) =>
  c.title ?? `You undid ${c.files.length === 1 ? c.files[0].path.split('/').pop() : plural(c.files.length, 'file')}`;
const headOf = (c: Copy) => ({
  id: c.id,
  kind: c.kind,
  title: titleOf(c),
  at: c.at,
  ...(!fromGit(c) && { until: c.at + 7 * DAY }),
});

const change = (f: Kept): KeptCopyText => ({
  old: (stateOf(f) === 'there' ? f.after : textOf(f.path)) ?? '',
  new: f.text ?? '',
});
function fileRow(f: Kept): KeptCopyFile {
  const { old, new: kept } = change(f);
  const marks = fileDiff(old, kept).map(([m]) => m);
  const count = (mark: string) => marks.filter((m) => m === mark).length;
  return { path: f.path, state: stateOf(f), add: count('+'), del: count('-') };
}

const answer = (act: (u: URL) => unknown) => (u: URL) => {
  try {
    return act(u);
  } catch (e) {
    return Response.json({ error: (e as Error).message }, { status: 500 });
  }
};
const idOf = (u: URL) => u.searchParams.get('id') ?? '';
export const copyGet: Record<string, (u: URL) => unknown> = {
  '/api/git/copies': () => ({
    copies: store()
      .filter((c) => !c.hidden)
      .sort((a, b) => b.at - a.at)
      .map((c): KeptCopy => ({ ...headOf(c), files: c.files.length })),
  }),
  '/api/git/copy': answer((u): KeptCopyPage => {
    const c = find(idOf(u));
    const files = c.files.map(fileRow);
    return { ...headOf(c), lost: files.filter((f) => f.state !== 'there').length, files };
  }),
  '/api/git/copy-file': answer((u) => {
    const path = u.searchParams.get('path');
    const f = find(idOf(u)).files.find((k) => k.path === path);
    if (!f) throw new Error(`${path} is not in that copy`);
    return change(f);
  }),
};

interface Sent {
  id?: string;
  paths?: string[];
  over?: string[];
  force?: boolean;
}

// Keeps the files as they are, then undoes them.
export function keepCopy(files: string[], undo: () => void, more: Named & Pick<Copy, 'was' | 'rows'> = {}) {
  const texts = files.map(textOf);
  undo();
  const id = `copy-${++made}`;
  store().push({
    id: `undo:${id}`,
    kind: 'undo',
    at: Date.now(),
    files: files.map((path, i) => ({ path, text: texts[i], after: textOf(path) })),
    ...more,
  });
  return { undone: { id, files } satisfies Undone };
}

function back(copy: Copy, { paths, over = [], force }: Sent) {
  const files = paths ? copy.files.filter((f) => paths.includes(f.path)) : copy.files;
  const changed = files.filter((f) => stateOf(f) === 'changed').map((f) => f.path);
  if (!force && changed.some((p) => !over.includes(p))) return { changed };
  if (full) {
    full = false;
    throw new Error(FULL);
  }
  const names = files.map((f) => f.path);
  const { hidden, ...named } = copy.was ?? { title: OWN, hidden: true };
  const kept = keepCopy(
    names,
    () => {
      for (const f of files) setText(f.path, f.text);
      copy.rows?.(names);
    },
    { ...named, hidden: hidden && !changed.length, was: { title: copy.title, hidden: copy.hidden || fromGit(copy) } },
  );
  if (!fromGit(copy)) {
    copy.files = copy.files.filter((f) => !files.includes(f));
    if (!copy.files.length) remove(copy.id);
  }
  return kept;
}
function remove(id: string) {
  find(id);
  copies = store().filter((c) => c.id !== id);
}

export const COPY_ACTIONS: Record<string, (sent: Sent) => unknown> = {
  'bring-back': (sent) => back(find(`undo:${sent.id}`), sent),
  'copy-back': (sent) => back(find(sent.id ?? ''), sent),
  'copy-remove': ({ id = '' }) => remove(id),
};

// What a pull left, as git's stash has it.
export function keepPulled(hash: string, path: string, text: string) {
  const files = [{ path, text, after: undefined }];
  store().push({ id: `stash:${hash}`, kind: 'pull', title: 'Did not fit after a pull', at: Date.now(), files });
}
