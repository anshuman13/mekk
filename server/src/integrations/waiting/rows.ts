import { needsYou, type NeedsRow } from '../../../../shared/chat/needsYou.js';
import type { BuildQuestion, ChatRun, LiveChat, PendingRequest } from '../../../../shared/protocol.js';
import { isQuiet } from '../../host/night/night.js';
import { askOfBuild, askOfRequest, onlyOpen, readPlan, type Ask } from './asks.js';

// One chat that waits for you, with what its notification says. Other Macs get it as it is.
export type WaitingRow = {
  chat: string;
  title: string;
  mac: string;
  since: number;
  // The request, build question or plan it shows.
  id: string;
  // Names it for the phone. A request you put off and that came back has another one, though its id is the same.
  ask: string;
  // Everything that waits in this chat, each time it came. One that has not rung yet rings.
  asks: string[];
  // The request is of the agent of a build's task.
  ofTask?: true;
  // The address of the Mac it waits on; this Mac without it.
  from?: string;
} & Ask;

// Names a row among those of all Macs.
export const keyOf = (r: Pick<WaitingRow, 'from' | 'chat'>) => `${r.from ?? ''} ${r.chat}`;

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
export const askOfRun = (r: ChatRun) =>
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

function askOf({ request, run, live }: Waits, question?: BuildAsks): Ask {
  if (request) return askOfRequest(request);
  if (question && run) return askOfBuild(run.id, question);
  if (!run || live?.asks?.some((a) => a.startsWith('plan:'))) return readPlan();
  return onlyOpen((run.asked && run.rounds.at(-1)?.line) || run.why);
}

export type BuildAsks = Exclude<BuildQuestion, { kind: 'request' }>;

// Two tasks of a build can ask at once, and the second stays when the first has its answer.
export const buildAskId = (ask: string, task: number | 'check') => `${ask}:${task}`;

export function rowOf(w: Waits, mac: string, question?: BuildAsks): WaitingRow {
  const asked = w.asks[0];
  const own = question ? buildAskId(asked, question.kind === 'check' ? 'check' : question.task) : asked;
  return {
    chat: w.chat,
    title: w.title,
    mac,
    since: w.since,
    id: w.request?.id ?? own,
    ask: own,
    asks: w.asks,
    ...askOf(w, question),
    ...(w.live?.ofTask && { ofTask: true as const }),
  };
}
