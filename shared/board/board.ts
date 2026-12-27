// The planning board's rules, also in Android (codex/board/BoardLogic.kt) and the desktop app (hub/board/rules.rs).
// Cases in shared/fixtures/board-moves.json and board-view.json run on all sides,
// those of `first`, `idea` and board-find.json only in the two apps.

// The stored values, in order: Unrefined, Backlog, In progress, Done, Canceled.
export const COLUMNS = ['ideas', 'planned', 'building', 'done', 'dropped'] as const;
export type Column = (typeof COLUMNS)[number];

// Where every new card lands.
export const FIRST_COLUMN: Column = 'ideas';
export const CANCELED: Column = 'dropped';

export const CARD = 'card';
// The row of a project: title is its name, text its summary, board_order its place in the list.
export const PROJECT = 'project';

export function columnOf(board: string | null | undefined): Column {
  if (board === 'check') return 'building';
  return COLUMNS.find((c) => c === board) ?? FIRST_COLUMN;
}

const isCanceled = (c: Pick<BoardCard, 'board'>) => columnOf(c.board) === CANCELED;

// What a card needs for its place: made is its creation time, group_name its project.
export type BoardCard = {
  id: string;
  board: string | null;
  board_order: number | null;
  group_name: string | null;
  // The task it is a subtask of.
  parent?: string | null;
  made: number;
};

export const projectOf = (group: string | null | undefined) => group?.trim() || null;

// The names that cards have, and those of the projects' own rows. A cancelled card alone makes no project.
export function projects(cards: Pick<BoardCard, 'board' | 'group_name'>[], rows: string[] = []): string[] {
  const used = cards.filter((c) => !isCanceled(c)).flatMap((c) => projectOf(c.group_name) ?? []);
  const names = [...used, ...rows.flatMap((n) => projectOf(n) ?? [])];
  const key = (name: string) => name.toLowerCase();
  const less = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);
  return [...new Set(names)].sort((a, b) => less(key(a), key(b)) || less(a, b));
}

// The task a card is a subtask of. There is one level: a card under a subtask, or whose parent is gone or cancelled,
// stands by itself.
export function parentOf<C extends BoardCard>(cards: C[], card: C): C | null {
  const on = (id: string | null | undefined) => cards.find((c) => c.id === id && !isCanceled(c)) ?? null;
  const parent = card.parent && card.parent !== card.id ? on(card.parent) : null;
  return parent && !(parent.parent && parent.parent !== parent.id && on(parent.parent)) ? parent : null;
}

export type Progress = { done: number; total: number; state: 'todo' | 'going' | 'done' };

// How far a project is by its tasks, or a task by its subtasks. Cancelled ones do not count.
export function progressOf(cards: BoardCard[]): Progress {
  const columns = cards.map((c) => columnOf(c.board)).filter((c) => c !== CANCELED);
  const [done, total] = [columns.filter((c) => c === 'done').length, columns.length];
  const state = total && done === total ? 'done' : done || columns.includes('building') ? 'going' : 'todo';
  return { done, total, state };
}

// Rounded down, so that 100 means all of them.
export const percentOf = (p: Progress) => (p.total ? Math.floor((100 * p.done) / p.total) : 0);

export type ProjectRow = { id: string; title: string | null; board_order: number | null; made: number };
export type Project = { name: string; row: string | null; progress: Progress };

// The list of projects: those with a row in their order, then the others by name, and the finished ones
// last. Subtasks do not count.
export function projectList(rows: ProjectRow[], cards: BoardCard[]): Project[] {
  const tasks = cards.filter((c) => !parentOf(cards, c));
  const at = (r: ProjectRow) => r.board_order ?? 0;
  const own = new Map<string, string>();
  for (const r of [...rows].sort((a, b) => at(a) - at(b) || a.made - b.made)) {
    const name = projectOf(r.title);
    if (name && !own.has(name)) own.set(name, r.id);
  }
  const names = [...own.keys(), ...projects(tasks).filter((n) => !own.has(n))];
  const all = names.map((name) => ({
    name,
    row: own.get(name) ?? null,
    progress: progressOf(tasks.filter((c) => projectOf(c.group_name) === name)),
  }));
  const over = (p: Project) => Number(p.progress.state === 'done');
  return all.sort((a, b) => over(a) - over(b));
}

// What a device remembers of the Board. A view saved before the projects has other fields, which are left out.
// columns: it shows the columns (the tabs on the phone) in place of the list.
export type BoardView = { project: string | null; columns: boolean };

export function readView(text: string | null | undefined): BoardView {
  try {
    const { project, columns } = JSON.parse(text ?? '{}') ?? {};
    return { project: typeof project === 'string' ? projectOf(project) : null, columns: columns === true };
  } catch {
    return { project: null, columns: false };
  }
}

// The project to filter by: a remembered one that is gone shows all.
export const shownProject = (cards: BoardCard[], view: Pick<BoardView, 'project'>, rows: string[] = []) =>
  view.project && projects(cards, rows).includes(view.project) ? view.project : null;

export const sortCards = <C extends BoardCard>(cards: C[]): C[] =>
  [...cards].sort((a, b) => (a.board_order ?? 0) - (b.board_order ?? 0) || a.made - b.made);

// The board_order of a card dropped at index among the others of its new column.
export function dropOrder(others: BoardCard[], index: number): number {
  const orders = sortCards(others).map((c) => c.board_order ?? 0);
  if (!orders.length) return 0;
  const at = Math.max(0, Math.min(index, orders.length));
  if (at === 0) return orders[0] - 1;
  if (at === orders.length) return orders[at - 1] + 1;
  return (orders[at - 1] + orders[at]) / 2;
}

// Each column's shown cards in order. Subtasks are on the page of their task.
export function viewCards<C extends BoardCard>(
  cards: C[],
  view: Pick<BoardView, 'project'>,
  rows: string[] = [],
): Record<Column, C[]> {
  const project = shownProject(cards, view, rows);
  const columns: Record<Column, C[]> = { ideas: [], planned: [], building: [], done: [], dropped: [] };
  for (const c of sortCards(cards)) {
    const col = columnOf(c.board);
    if (!parentOf(cards, c) && (!project || projectOf(c.group_name) === project)) columns[col].push(c);
  }
  return columns;
}

export const cardChats = (chats: string | null | undefined) => (chats ?? '').split(/\s+/).filter(Boolean);

export function linkChat(chats: string | null | undefined, chat: string): string | null {
  const ids = cardChats(chats);
  return ids.includes(chat) ? null : [...ids, chat].join(' ');
}

const specKey = (spec: string) =>
  spec
    .trim()
    .replace(/^\.\//, '')
    .replace(/^\.agentview\//, '.mekk/');
const repoKey = (repo: string) => repo.replace(/\/+$/, '');

export type LinkableCard = {
  id: string;
  profile: string;
  status?: unknown;
  deleted?: unknown;
  spec?: unknown;
  repo?: unknown;
  chats?: unknown;
};

export function linkBuildToCard<C extends LinkableCard>(
  cards: C[],
  build: { chat: string; spec: string; repo: string },
): { card: C; chats: string }[] {
  return cards.flatMap((card) => {
    const { status, deleted, spec, repo, chats } = card;
    if (status !== CARD || deleted || typeof spec !== 'string' || typeof repo !== 'string') return [];
    if (specKey(spec) !== specKey(build.spec) || repoKey(repo) !== repoKey(build.repo)) return [];
    const next = linkChat(typeof chats === 'string' ? chats : null, build.chat);
    return next ? [{ card, chats: next }] : [];
  });
}
