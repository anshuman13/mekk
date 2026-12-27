import path from 'node:path';
import { isMuted } from '../agent/mutes.js';
import { needsState } from '../../../shared/chat/needsYou.js';
import { banner } from '../../../shared/node/banner.js';
import { pushNtfy } from '../../../shared/node/ntfy.js';
import { type PushExtra, view } from '../../../shared/node/pushPayload.js';
import { readQuiet } from '../../../shared/node/quiet.js';
import { showsNow } from '../../../shared/quiet.js';
import type { ChatRun, LiveChat, ServerMessage } from '../../../shared/protocol.js';
import { stripRound } from '../../../shared/workspace/edits.js';
import { providerLabel } from '../../../shared/workspace/providers.js';
import { type NoticeKinds, noticeKinds } from '../settings.js';

// Whether a notification may show on this Mac now: not at night, and not of a kind you turned off.
export const mayShow = (kind: keyof NoticeKinds, chat = false, at?: number) =>
  noticeKinds()[kind] && showsNow(readQuiet(), kind, chat, Date.now(), at);

const last = new Map<string, number>();
// biome-ignore lint/style/noProcessEnv: only the link in a notification; tests clear both ports
export const APP = `http://localhost:${process.env.AGENTVIEW_PORT ?? process.env.PORT ?? 7777}`;

function detail(m: ServerMessage) {
  if (m.type === 'event' && m.event.kind === 'result')
    return stripRound(m.event.text).trim().split('\n')[0] || 'Turn ended';
  return null;
}

const ofChat = (chat: LiveChat) => ({
  target: { type: 'chat' as const, id: chat.id },
  ...(chat.sessionId && { sessionId: chat.sessionId }),
});

function awayExtra(m: ServerMessage, chat: LiveChat): PushExtra {
  return {
    kind: chat.failed ? 'failed' : 'finished',
    ...ofChat(chat),
    ...(chat.run && { inRun: true }),
    ...(m.type === 'event' && { at: m.event.at }),
  };
}

// The end of a turn that nobody looks at. What waits for you is told by waiting/.
export function notifyAway(m: ServerMessage, away: () => LiveChat | null, desktopActive: () => boolean = () => false) {
  const body = detail(m);
  if (body === null) return;
  const chat = away();
  if (!chat) return;
  // It goes on when the command ends, and that turn says it is finished.
  if (chat.commands && !chat.failed) return;
  const prev = last.get(chat.id);
  if (prev && Date.now() - prev < 30_000) return;
  last.set(chat.id, Date.now());
  const extra = awayExtra(m, chat);
  const title = `${providerLabel(chat.provider)} ${extra.kind} in ${path.basename(chat.cwd)}`;
  const line = body.split(/(?<=[.!?])\s|\n/)[0].slice(0, 200);
  post(title, chat.title, line, extra, `${APP}/?chat=${chat.id}`, !desktopActive());
}

export function notifyRunEnded(run: ChatRun, repo: string, push: boolean, failed: boolean) {
  const title = `${run.kind === 'build' ? 'Build' : 'Job'} ended`;
  const extra: PushExtra = {
    kind: failed ? 'failed' : 'finished',
    target: { type: 'chat', id: run.chatId },
    run: run.id,
    ...(run.sessionId && { sessionId: run.sessionId }),
    // One that ended before its stop time is told then. A stop time at the end of the night still belongs to the night.
    ...(run.endedAt && { at: Math.max(run.endedAt, (run.until ?? 0) - 1) }),
  };
  post(`${title}${repo ? ` in ${repo}` : ''}`, run.title, run.why, extra, `${APP}/?chat=${run.chatId}`, push);
}

export const notice = (kind: PushExtra['kind'], id: 'sessions' | 'mordin' = 'sessions'): PushExtra => ({
  kind,
  target: view(id),
});

// Nothing goes out for a muted chat. Sent when the mutes cannot be read.
async function silenced({ sessionId }: PushExtra) {
  return !!sessionId && (await isMuted(sessionId).catch(() => false));
}

export function post(
  title: string,
  subtitle: string,
  body: string,
  extra: PushExtra,
  url = `${APP}/?view=chats`,
  toPhone = true,
) {
  void silenced(extra).then((quiet) => {
    if (quiet) return;
    if (toPhone) void pushNtfy(title, subtitle, body, url, '', extra);
    if (
      extra.kind !== 'answered' &&
      extra.kind !== 'quiet' &&
      // A page of the project is no chat that waits, so it does not ring at night.
      mayShow(extra.kind, extra.target?.type === 'chat' && !extra.page, extra.at)
    )
      banner(title, subtitle, body, url);
  });
}

export const STALL_MS = 10 * 60_000;
export const BUILD_STALL_MS = 8 * 60_000;

// A chat with only requests you put off waits for you, so it is not stuck.
export const watched = (s: { session: { running: boolean }; pending: { until?: number }[] }) =>
  s.pending.length ? s.pending.some((r) => !r.until) : s.session.running;

export function stallWatch(
  onStall: (id: string) => void,
  every = 60_000,
  limit: (id: string) => number = () => STALL_MS,
) {
  const at = new Map<string, number>();
  const stalled = new Set<string>();
  setInterval(() => {
    for (const [id, t] of at) {
      if (stalled.has(id) || Date.now() - t < limit(id)) continue;
      stalled.add(id);
      onStall(id);
    }
  }, every).unref();
  return {
    seen(id: string, running: boolean) {
      if (running) at.set(id, Date.now());
      else at.delete(id);
      return stalled.delete(id);
    },
    stalled: (id: string) => stalled.has(id),
  };
}

export type OpenTool = { name: string; since: number };

export function stallReason(
  chat: Pick<LiveChat, 'ask'> & { openTool?: OpenTool },
  lastEvent: number,
  now = Date.now(),
) {
  const minutes = (since: number) => Math.floor((now - since) / 60_000);
  if (chat.ask) return `Waiting for your approval: ${chat.ask}`;
  if (chat.openTool) return `Running ${chat.openTool.name} for ${minutes(chat.openTool.since)} minutes`;
  return `No output for ${minutes(lastEvent)} minutes`;
}

export function stallBody(
  chat: Pick<LiveChat, 'ask' | 'lastActive'>,
  openTool: OpenTool | undefined,
  build?: { stalled(): void },
) {
  const retry = !!build && !chat.ask;
  if (retry) build.stalled();
  return (
    stallReason({ ask: chat.ask, openTool }, chat.lastActive) +
    (retry ? '; the build step was stopped and is retried' : '')
  );
}

export function notifyStall(chat: LiveChat, body: string, viewers: number, desktopActive: boolean) {
  // One that waits for you has its place already.
  if (viewers > 0 || needsState(chat) === 'needs') return;
  post(
    `${providerLabel(chat.provider)} is quiet in ${path.basename(chat.cwd)}`,
    chat.title,
    body,
    { kind: 'needs', ...ofChat(chat) },
    `${APP}/?chat=${chat.id}`,
    !desktopActive,
  );
}
