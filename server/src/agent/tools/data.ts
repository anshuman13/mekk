import { z } from 'zod';
import { CANCELED, COLUMNS, type Column, CARD, columnOf, FIRST_COLUMN } from '../../../../shared/board/board.js';
import { sameAsk } from '../../../../shared/chat/sameAsk.js';
import { nextRun, SCHEDULE_HELP } from '../../../../shared/tasks/schedule.js';
import { shownTitle } from '../../../../shared/util.js';
import { type HubRow, hubPush, hubRows } from '../../integrations/assistant.js';
import { profileOf } from '../../settings.js';
import { defineTool, type ToolCtx } from './tool.js';

// The four tools for what Mekk keeps for the user: the Board, tasks and notes, meetings and jobs. Wiki pages and claims
// go through wiki_propose.

type Ctx = Pick<ToolCtx, 'cwd' | 'chatId'> & Partial<Pick<ToolCtx, 'host'>>;
type Fields = Record<string, string | number | null | undefined>;
// What a tool shows of a row, in the names it takes.
type Shown = Record<string, unknown>;

const does = z.enum(['find', 'add', 'change']).describe('change replaces only the fields it gets.');
const id = z.string().optional().describe('For everything about one, or the one to change.');
const query = z.string().optional().describe('Words to search for.');
const text = z.string().nullable().optional();
const TIME = 'A time, like 2026-11-02T09:00:00+01:00.';
// Rows hold times as epoch ms.
const time = z
  .string()
  .refine((t) => !Number.isNaN(Date.parse(t)), TIME)
  .nullable()
  .optional()
  .describe(TIME);

const ms = (t: string | null | undefined) => (t ? Date.parse(t) : t);
const day = (at: unknown) => (typeof at === 'number' ? new Date(at).toISOString() : null);
const without = (o: Fields) =>
  Object.fromEntries(Object.entries(o).flatMap(([k, v]) => (v === undefined ? [] : [[k, v]])));
const filled = (o: Shown) => Object.fromEntries(Object.entries(o).filter(([, v]) => v != null && v !== ''));
const clip = (v: unknown) => (typeof v === 'string' && v.length > 300 ? `${v.slice(0, 300)}...` : v);

const own = async (cwd: string, table: string) => (await hubRows(table)).filter((r) => r.profile === profileOf(cwd));

const push = (cwd: string, table: string, rowId: string, fields: Fields) =>
  hubPush([{ table, id: rowId, profile: profileOf(cwd), updated_at: Date.now(), fields: without(fields) }]);

// The newest rows that have every word, each on a line, or all of the one with this id.
function found<R extends HubRow>(rows: R[], show: (r: R) => Shown, words = '', one?: string) {
  if (one) {
    const row = rows.find((r) => r.id === one);
    return row ? JSON.stringify({ id: row.id, ...filled(show(row)) }, null, 1) : `Nothing has the id ${one}.`;
  }
  const ws = words.toLowerCase().split(/\s+/).filter(Boolean);
  const hits = rows
    .map((r) => ({ r, shown: filled(show(r)) }))
    .filter(({ shown }) => ws.every((w) => Object.values(shown).join(' ').toLowerCase().includes(w)))
    .sort((a, b) => b.r.updated_at - a.r.updated_at)
    .slice(0, 20)
    .map(({ r, shown }) =>
      JSON.stringify({ id: r.id, ...Object.fromEntries(Object.entries(shown).map(([k, v]) => [k, clip(v)])) }),
    );
  return hits.join('\n') || 'Nothing matches.';
}

const CLOSED_MS = 30 * 86_400_000;

// A new task whose title matches an open, suggested or unassigned task, or one done or dismissed in the last 30 days, so a scheduled
// or unattended chat does not add it again.
// biome-ignore lint/suspicious/noExplicitAny: hub rows from our own hub; status, title and updated_at are compared, never stored
export function trackedAs(rows: Record<string, any>[], fields: Fields, now = Date.now()) {
  if (!['open', 'suggested', undefined, null].includes(fields.status as string) || typeof fields.title !== 'string')
    return undefined;
  const title = fields.title;
  return rows.find(
    (r) =>
      (['open', 'suggested', 'unassigned'].includes(r.status) ||
        (['done', 'dismissed'].includes(r.status) && r.updated_at > now - CLOSED_MS)) &&
      (r.title?.trim() || r.text?.trim()) &&
      sameAsk(shownTitle(r), title),
  );
}

// A new item names the chat that made it as its source, which the item opens.
async function addItem({ cwd, chatId }: Ctx, fields: Fields) {
  const dup = trackedAs(await own(cwd, 'items'), fields);
  if (dup) return `Already tracked: ${shownTitle(dup)} [${dup.id}] (${dup.status})`;
  const rowId = crypto.randomUUID();
  const source = chatId ? { source: 'chat', source_url: `/?session=${encodeURIComponent(chatId)}` } : {};
  await push(cwd, 'items', rowId, { ...source, ...fields });
  return `Added [${rowId}].`;
}

const NO_TITLE = 'Give it a title.';

type Card = HubRow & { board: string | null; group_name: string | null };

export const boardTool = defineTool({
  name: 'board',
  description:
    'The tasks of the Board. Add one only when the user wants it there. A new one lands in Unrefined. Move it to Backlog only when the user has said yes to it. Move it to dropped (Canceled) when the user no longer wants it: it stays on the Board and can be moved back. Read a task before you change its text.',
  schema: {
    do: does,
    query,
    id,
    project: z.string().optional().describe('Its name, as on the Board.'),
    column: z
      .enum(COLUMNS)
      .optional()
      .describe(
        'ideas (Unrefined), planned (Backlog), building (In progress), done or dropped (Canceled). A find without it leaves out the cancelled tasks.',
      ),
    title: z.string().min(1).optional(),
    text,
    parent: z.string().nullable().optional().describe('The id of the task this is a part of.'),
  },
  async handler(a, ctx) {
    const cards = ((await own(ctx.cwd, 'items')) as Card[]).filter((r) => r.status === CARD);
    if (a.do === 'find') {
      const show = (r: Card) => ({
        project: r.group_name,
        column: columnOf(r.board),
        title: r.title,
        text: r.text,
        parent: r.parent,
        parts:
          a.id &&
          cards.filter((c) => c.parent === r.id).map((c) => ({ id: c.id, title: c.title, column: columnOf(c.board) })),
      });
      const same = (r: Card, [name, column]: [string | undefined, Column | undefined]) =>
        (!name || r.group_name?.trim().toLowerCase() === name.trim().toLowerCase()) &&
        (column ? columnOf(r.board) === column : columnOf(r.board) !== CANCELED);
      return found(a.id ? cards : cards.filter((r) => same(r, [a.project, a.column])), show, a.query, a.id);
    }
    const parent = cards.find((r) => r.id === a.parent);
    if (a.parent && !parent) return `Nothing on the Board has the id ${a.parent}.`;
    const fields = { title: a.title, text: a.text, group_name: a.project, parent: a.parent };
    if (a.do === 'add') {
      if (!a.title) return NO_TITLE;
      const group = a.project ?? parent?.group_name;
      // A build that adds one worked it out by itself.
      const idea = ctx.host?.task ? { idea: 1 } : {};
      return addItem(ctx, { ...fields, group_name: group, status: CARD, board: FIRST_COLUMN, ...idea });
    }
    if (!cards.some((r) => r.id === a.id)) return `Nothing on the Board has the id ${a.id}.`;
    await push(ctx.cwd, 'items', a.id as string, { ...fields, board: a.column });
    return 'Changed.';
  },
});

const TASK_STATUS = ['open', 'suggested', 'done'] as const;
const isTask = (r: HubRow) => (TASK_STATUS as readonly unknown[]).includes(r.status);

export const tasksTool = defineTool({
  name: 'tasks',
  description:
    "The user's own tasks and notes in Mordin. Work on a project goes on the Board. Read a task before you change its text.",
  schema: {
    do: does,
    query,
    id,
    kind: z.enum(['task', 'note']).optional().describe('task or note.'),
    status: z.enum(TASK_STATUS).optional().describe('open, suggested or done.'),
    title: z.string().min(1).optional(),
    text,
    people: text,
    tags: z.array(z.string()).optional(),
    priority: z.number().int().nullable().optional(),
    due: time,
    remind: z
      .number()
      .int()
      .nullable()
      .optional()
      .describe('How many minutes before the due time to remind the user. -1 for never.'),
    snoozed_until: time,
  },
  async handler(a, ctx) {
    const rows = (await own(ctx.cwd, 'items')).filter((r) => isTask(r) || r.status === 'note');
    if (a.do === 'find') {
      const show = (r: HubRow) => ({
        kind: r.status === 'note' ? 'note' : 'task',
        status: r.status === 'note' ? null : r.status,
        title: r.title,
        text: r.text,
        people: r.people,
        tags: r.tags,
        priority: r.priority,
        due: day(r.at),
        remind: r.remind,
        snoozed_until: day(r.snoozed_until),
        meeting: r.meeting_id,
        source: r.source_url,
      });
      const wanted = (r: HubRow) =>
        (!a.kind || (a.kind === 'note') === (r.status === 'note')) && (!a.status || r.status === a.status);
      return found(a.id ? rows : rows.filter(wanted), show, a.query, a.id);
    }
    const row = rows.find((r) => r.id === a.id);
    if (a.do === 'change' && !row) return `No task or note has the id ${a.id}.`;
    const wasNote = row?.status === 'note';
    const task = a.kind === 'task' && (wasNote || !row) ? 'open' : undefined;
    const fields = {
      title: a.title,
      text: a.text,
      people: a.people,
      tags: a.tags?.join(' '),
      priority: a.priority,
      at: ms(a.due),
      remind: a.remind,
      snoozed_until: ms(a.snoozed_until),
      status: a.kind === 'note' ? 'note' : (a.status ?? task),
    };
    if (row) {
      await push(ctx.cwd, 'items', row.id, fields);
      return 'Changed.';
    }
    return a.title ? addItem(ctx, { ...fields, status: fields.status ?? 'open' }) : NO_TITLE;
  },
});

// Decisions are kept as a list in JSON.
function listOf(v: unknown): unknown {
  try {
    return JSON.parse(v as string);
  } catch {
    return v;
  }
}

// all: what came out of every meeting, for a meeting shown whole.
const meeting = (r: HubRow, all: HubRow[] | null) => ({
  title: r.title,
  starts_at: day(r.starts_at),
  ends_at: day(r.ends_at),
  people: r.people,
  notes: r.notes,
  summary: r.summary,
  decisions: listOf(r.decisions),
  links: r.links,
  transcript: all && r.transcript,
  actions: all
    ?.filter((i) => i.meeting_id === r.id)
    .map((i) => filled({ id: i.id, title: i.title, text: i.text, status: i.status, people: i.people })),
});

export const meetingsTool = defineTool({
  name: 'meetings',
  description:
    "The user's meetings, with notes, summary, decisions, transcript and what has to be done after them. Read a meeting before you change its notes.",
  schema: {
    do: does,
    query,
    id,
    title: z.string().min(1).optional(),
    starts_at: time,
    ends_at: time,
    people: text,
    notes: text,
    summary: text,
    decisions: z.array(z.string()).optional(),
    actions: z
      .array(z.object({ id: z.string().optional(), title: z.string().min(1), text }))
      .optional()
      .describe('What has to be done after it, each with a title and text. One with an id is changed.'),
  },
  async handler(a, ctx) {
    const meetings = await own(ctx.cwd, 'meetings');
    const items = (await own(ctx.cwd, 'items')).filter((r) => r.meeting_id);
    if (a.do === 'find') {
      return found(meetings, (r) => meeting(r, a.id ? items : null), a.query, a.id);
    }
    if (a.do === 'change' && !meetings.some((r) => r.id === a.id)) return `No meeting has the id ${a.id}.`;
    if (a.do === 'add' && !(a.title && a.starts_at)) return 'Give it a title and a start time.';
    const strange = a.actions?.find((x) => x.id && !items.some((i) => i.id === x.id && i.meeting_id === a.id));
    if (strange) return `The meeting has no action with the id ${strange.id}.`;
    const rowId = a.do === 'add' ? crypto.randomUUID() : (a.id as string);
    const fields = without({
      title: a.title,
      starts_at: ms(a.starts_at),
      ends_at: ms(a.ends_at),
      people: a.people,
      notes: a.notes,
      summary: a.summary,
      decisions: a.decisions && JSON.stringify(a.decisions),
    });
    if (Object.keys(fields).length) await push(ctx.cwd, 'meetings', rowId, fields);
    const said = [a.do === 'add' ? `Added [${rowId}].` : 'Changed.'];
    for (const { id: action, ...x } of a.actions ?? []) {
      if (action) await push(ctx.cwd, 'items', action, x);
      else
        said.push(`${x.title}: ${await addItem(ctx, { ...x, status: 'open', source: 'action', meeting_id: rowId })}`);
    }
    return said.join('\n');
  },
});

const job = (r: HubRow) => ({
  name: r.name,
  prompt: r.prompt,
  enabled: Boolean(r.enabled),
  schedule: r.schedule,
  next_run: day(r.next_run_at),
  tools: r.tools,
  quiet: Boolean(r.quiet),
  repo: r.repo,
});

const onOff = (b: boolean | undefined) => (b === undefined ? undefined : Number(b));

// Why a job can't be written so, null when it can.
function jobProblem(a: { name?: string; prompt?: string; schedule?: string }, row: HubRow | undefined) {
  // Its repo lets a job write code.
  if (row?.repo) return 'A job with a repo is changed on the job page only.';
  if (a.schedule !== undefined && nextRun(a.schedule, Date.now()) == null)
    return `The schedule "${a.schedule}" never runs. Use ${SCHEDULE_HELP}.`;
  return row || (a.name && a.prompt && a.schedule) ? null : 'Give it a name, a prompt and a schedule.';
}

export const jobsTool = defineTool({
  name: 'jobs',
  description:
    'Prompts that run on a schedule. A job only reads, adds tasks to Mordin, can send a notification and can turn itself off, plus the tools you list. It reaches other services through connectors. List "browser" only when the user said outright that the job may use it, and otherwise tell them which connector is missing.',
  schema: {
    do: does,
    query,
    id,
    name: z.string().min(1).optional(),
    prompt: z.string().min(1).optional(),
    enabled: z.boolean().optional(),
    schedule: z
      .string()
      .optional()
      .describe(
        '"hourly", "daily HH:MM", "weekdays HH:MM", "weekly <day> HH:MM", "once YYYY-MM-DD HH:MM" or a 5-field cron line, in local time.',
      ),
    tools: z.array(z.string()).optional().describe('Names of MCP tools. `*` matches the rest of a name.'),
    quiet: z.boolean().optional().describe('true for no notification when there is nothing new.'),
  },
  async handler(a, { cwd, unattended }) {
    // A job runs with the tools it lists, so a chat that runs by itself must not make or change one.
    if (unattended && a.do !== 'find') return 'An unattended chat cannot create or change jobs.';
    const jobs = await own(cwd, 'jobs');
    if (a.do === 'find') return found(jobs, job, a.query, a.id);
    const row = jobs.find((r) => r.id === a.id);
    if (a.do === 'change' && !row) return `No job has the id ${a.id}.`;
    const problem = jobProblem(a, row);
    if (problem) return problem;
    const rowId = row?.id ?? crypto.randomUUID();
    const enabled = a.enabled ?? (row ? undefined : true);
    await push(cwd, 'jobs', rowId, {
      name: a.name,
      prompt: a.prompt,
      schedule: a.schedule,
      tools: a.tools?.join(', '),
      enabled: onOff(enabled),
      quiet: onOff(a.quiet),
      // The hub plans the next run again from the new schedule.
      ...((a.schedule !== undefined || enabled !== undefined) && { next_run_at: null }),
    });
    return row ? 'Changed.' : `Added [${rowId}].`;
  },
});
