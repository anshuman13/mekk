import { MCP_BAD, type ChatEvent, type ChatRun, type LiveChat, type PendingRequest } from '../../../shared/protocol.js';
import { waitedFor } from '../../../shared/chat/commands.js';
import { chatTitle } from '../../../shared/util.js';
import { replyLine } from '../../../shared/workspace/edits.js';
import { latestTodos, todoCount } from '../../../shared/tasks/todos.js';
import { prChecks, repoKey } from '../integrations/github.js';
import type { OpenTool } from '../integrations/notify.js';
import { cut } from '../integrations/waiting/cutInput.js';
import type { AgentSession } from '../session/session.js';
import { costsOf, modelField } from './summaryCache.js';
import { isQuiet } from './night/night.js';
import { liveAgents } from './restore/restore.js';
import { editsOf, runField } from './liveFields.js';

export const lastActive = (chat: AgentSession) => chat.state.events.at(-1)?.at ?? chat.created;

type Of<K extends ChatEvent['kind']> = Extract<ChatEvent, { kind: K }>;
type Scan = {
  events: ChatEvent[];
  length: number;
  status?: Of<'status'>;
  firstUser?: Of<'user'>;
  agents: Of<'agent'>[];
  open: Map<string, OpenTool>;
};
const scans = new WeakMap<AgentSession, Scan>();

function scanEvent(s: Scan, e: ChatEvent, titled: boolean) {
  if (e.kind === 'status') s.status = e;
  else if (e.kind === 'user' && titled) s.firstUser ??= e;
  else if (e.kind === 'agent') s.agents.push(e);
  else if (e.kind === 'tool_use') s.open.set(e.id, { name: e.name, since: e.at });
  else if (e.kind === 'tool_result') s.open.delete(e.toolUseId);
  else if (e.kind === 'result') s.open.clear();
}

function scanOf(chat: AgentSession) {
  const { events } = chat.state;
  let s = scans.get(chat);
  if (!s || s.events !== events || s.length > events.length) {
    s = { events, length: 0, agents: [], open: new Map() };
    scans.set(chat, s);
  }
  for (let i = s.length; i < events.length; i++) scanEvent(s, events[i], i >= chat.titleFrom);
  s.length = events.length;
  return s;
}

export function openTool(chat: AgentSession): OpenTool | undefined {
  if (!chat.state.session.running) return undefined;
  return [...scanOf(chat).open.values()].at(-1);
}

function nowField(e: Of<'status'> | undefined) {
  return e ? { now: { text: e.text, at: e.at, ...(e.done && { done: e.done }), ...(e.next && { next: e.next }) } } : {};
}

export function askLabel(r: PendingRequest | undefined) {
  if (!r) return undefined;
  if (r.kind === 'question') return 'Question';
  return r.toolName === 'ExitPlanMode' ? 'Plan approval' : r.title;
}

export function firstRequest(r: PendingRequest | undefined): PendingRequest | undefined {
  if (!r || r.kind === 'question') return r;
  return { ...r, input: cut(r.input) as Record<string, unknown> };
}

type SummaryInputs = {
  stalled: boolean;
  unseen: boolean;
  quietTurns?: boolean;
  run: Parameters<typeof runField>[0];
  refresh: () => void;
};

function prChecksField(cwd: string, pr: number, refresh: () => void) {
  const checks = prChecks(cwd, pr, refresh);
  return checks && checks !== 'none' ? { prChecks: checks } : {};
}

function asksField(
  { state: { pending, session }, plans, approvals }: AgentSession,
  run?: ChatRun,
): Pick<LiveChat, 'pending' | 'later' | 'quiet' | 'ask' | 'asks' | 'ofTask' | 'request'> {
  const open = pending.filter((r) => !r.until);
  const held = (r: PendingRequest) => Boolean(run?.engine && isQuiet(run) && approvals.isShared(r.id));
  const loud = open.filter((r) => !held(r));
  const quiet = open.length - loud.length;
  // One that is quiet until the stop time does not stand before one that is not.
  const first = loud[0] ?? open[0];
  const times = pending.flatMap((r) => r.until ?? []);
  const later = times.length ? { later: Math.min(...times) } : {};
  if (first)
    return {
      pending: open.length,
      ...later,
      ...(quiet && { quiet }),
      ask: askLabel(first),
      ...(loud.length && { asks: loud.map((r) => approvals.timeOf(r.id)) }),
      ...(approvals.isShared(first.id) && { ofTask: true as const }),
      request: firstRequest(first),
    };
  if (pending.length) return { pending: 0, ...later };
  // Not while it works, because the turn may change the plan.
  if (!plans.ready || session.running || session.readOnly) return { pending: 0 };
  const { slug = '', at = 0 } = session.plan ?? {};
  return { pending: 1, ask: 'Build plan', asks: [`plan:${slug}:${at}`] };
}

// Only with something to go on with: without it the wait ends by itself, and there is nothing to tell in a list.
export function waitsField({ wait, waiting }: AgentSession): Pick<LiveChat, 'waits'> {
  const now = wait?.now;
  if (!now || !(now.cut || waiting.queued.length)) return {};
  return { waits: { why: now.why, ...(now.until && { until: now.until }) } };
}

const linksOf = ({
  spawnedBy,
  sideOf,
  archived,
}: AgentSession): Pick<LiveChat, 'spawnedBy' | 'sideOf' | 'archived'> => ({
  ...(spawnedBy && { spawnedBy }),
  ...(sideOf && { sideOf }),
  ...(archived && { archived: true as const }),
});

export function summary(chat: AgentSession, { stalled, unseen, quietTurns, run, refresh }: SummaryInputs): LiveChat {
  const s = chat.state;
  const todos = latestTodos(s.events);
  const progress = todos && todoCount(todos);
  const scan = scanOf(chat);
  const agentList = liveAgents(scan.agents);
  const commands = waitedFor(s.session.shells).length;
  const firstPrompt = scan.firstUser;
  const { cost, spend } = costsOf(s.events, new Date().setHours(0, 0, 0, 0));
  return {
    id: chat.id,
    sessionId: s.session.sessionId,
    ...(chat.firstSession && chat.firstSession !== s.session.sessionId && { firstSession: chat.firstSession }),
    ...linksOf(chat),
    cwd: chat.cwd,
    ...(s.session.workDir && { workDir: s.session.workDir }),
    title: chat.title || (firstPrompt ? chatTitle(firstPrompt.text) : 'New chat'),
    running: s.session.running,
    agents: agentList.length,
    ...(agentList.length > 0 && { agentList }),
    ...(commands > 0 && { commands }),
    ...nowField(scan.status),
    ...asksField(chat, run),
    status: s.status,
    lastActive: lastActive(chat),
    mcpFailed: s.session.mcp.filter((m) => MCP_BAD.includes(m.status)).length,
    cost,
    ...(Object.keys(spend.week).length > 0 && { spend }),
    stalled,
    ...(chat.failed && { failed: true }),
    ...waitsField(chat),
    ...(unseen && { unseen: true }),
    ...(quietTurns && { quietTurns }),
    ...modelField(s.session.model),
    ...(s.session.provider && { provider: s.session.provider }),
    last: replyLine(s.events),
    edits: editsOf(chat),
    ...(s.session.pr && {
      pr: s.session.pr,
      prRepo: repoKey(chat.cwd),
      ...prChecksField(chat.cwd, s.session.pr, refresh),
    }),
    ...(progress && progress.done < progress.total && { todos: progress }),
    ...runField(run),
  };
}
