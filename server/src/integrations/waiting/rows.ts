import { needsYou, type NeedsRow } from '../../../../shared/chat/needsYou.js';
import type { BuildQuestion, ChatRun, LiveChat, PendingRequest } from '../../../../shared/protocol.js';
import { isQuiet } from '../../host/night/night.js';

// One chat that waits for you, with what its notification says. Other Macs get it as it is.
export type WaitingRow = {
  chat: string;
  title: string;
  mac: string;
  since: number;
  // The request, build question or plan it shows.
  id: string;
  // Everything that waits in this chat, each time it came. One that has not rung yet rings.
  asks: string[];
  // What it asks, and what that is about.
  text: string;
  detail?: string;
  ofTask?: true;
};

// What a row is made from, on the Mac of the chat.
export type Waits = {
  chat: string;
  sessionId?: string | null;
  title: string;
  since: number;
  asks: string[];
  live?: LiveChat;
  run?: ChatRun;
  request?: PendingRequest;
};

// A run whose chat is closed waits too.
function closedChats(chats: Map<string, LiveChat>, runs: ChatRun[]): (NeedsRow & { sessionId: string })[] {
  return runs
    .filter((r) => r.needsYou && !chats.has(r.chatId))
    .map((r) => ({
      id: r.chatId || r.sessionId,
      sessionId: r.sessionId,
      title: r.title,
      lastActive: r.rounds.at(-1)?.at ?? r.startedAt,
      run: r,
    }));
}

// Names what a run waits with. A build on the engine asks again under the same task, so the time of the question counts.
const askOfRun = (r: ChatRun) =>
  `run:${r.id}:${(r.engine && r.rounds.filter((x) => x.outcome === 'question').at(-1)?.at) || r.round}`;

// The chats that wait, in the order of Needs you. A build before its stop time stays out.
export function waitsOf(chats: Map<string, LiveChat>, runs: ChatRun[], now = Date.now()): Waits[] {
  const all: (NeedsRow & { sessionId?: string | null })[] = [...chats.values(), ...closedChats(chats, runs)];
  return needsYou(all).flatMap(({ chat, state }) => {
    if (state !== 'needs') return [];
    const live = chats.get(chat.id);
    const run = runs.find((r) => r.id === chat.run?.id);
    const asked = (!live?.quietTurns && live?.asks) || [];
    const needs = run?.needsYou && !isQuiet(run, now) ? run : undefined;
    if (!asked.length && !needs) return [];
    return [
      {
        chat: chat.id,
        sessionId: chat.sessionId,
        title: chat.title,
        since: chat.lastActive,
        asks: [...asked, ...(needs ? [askOfRun(needs)] : [])],
        ...(live && { live }),
        ...(needs && { run: needs }),
        ...(asked.length && live?.request && { request: live.request }),
      },
    ];
  });
}

export const PLAN_READY = 'The plan is ready to read';

function wordsOf({ request, run, live }: Waits, question?: BuildQuestion): Pick<WaitingRow, 'text' | 'detail'> {
  if (request?.kind === 'question') return { text: request.questions[0]?.question ?? 'It has a question' };
  if (request) {
    if (request.toolName === 'ExitPlanMode') return { text: PLAN_READY };
    const { command } = request.input;
    return { text: request.title, detail: typeof command === 'string' ? command : request.detail };
  }
  if (question) return { text: question.needs.text, detail: question.needs.example };
  if (!run || live?.asks?.some((a) => a.startsWith('plan:'))) return { text: PLAN_READY };
  return { text: (run.asked && run.rounds.at(-1)?.line) || run.why };
}

// Two tasks of a build can ask at once, and the second stays when the first has its answer.
const idOf = (ask: string, question?: BuildQuestion) =>
  question ? `${ask}:${question.kind === 'check' ? 'check' : question.task}` : ask;

export function rowOf(w: Waits, mac: string, question?: BuildQuestion): WaitingRow {
  const { detail, text } = wordsOf(w, question);
  return {
    chat: w.chat,
    title: w.title,
    mac,
    since: w.since,
    id: w.request?.id ?? idOf(w.asks[0], question),
    asks: w.asks,
    text,
    ...(detail && { detail }),
    ...(w.live?.ofTask && { ofTask: true as const }),
  };
}
