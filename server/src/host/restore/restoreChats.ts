import { readFile, rm } from 'node:fs/promises';
import { errText } from '../../../../shared/util.js';
import { resolveRoute } from '../../agent/registry.js';
import type { AgentSession } from '../../session/session.js';
import { parseSaved, type PersistedChat } from './restore.js';
import { openFresh, openSaved } from '../chats.js';
import { runs } from '../listing.js';
import { RESTORE, saveSoon } from './persist.js';
import { bySession, hub, live } from '../state.js';

// Behind a turn that goes on, the queue goes on too; otherwise it waits, as after any other failed turn.
function restoreQueue(chat: AgentSession, s: PersistedChat, queued: { id: string; text: string }[]) {
  if (s.stopped?.midTurn && !s.held && chat.state.session.running)
    for (const q of queued) chat.waiting.queue(q.text, q.id);
  else chat.waiting.restore(queued);
}

function goOnOrWait(chat: AgentSession, s: PersistedChat) {
  if (s.stopped && !s.wait) chat.resumeStopped(s.stopped);
  if (s.queued?.length) restoreQueue(chat, s, s.queued);
  if (s.wait) chat.wait.start({ ...s.wait, cut: s.wait.cut || Boolean(s.stopped) });
}

const notOpened = (what: string) => (err: unknown) => {
  console.error(`could not reopen ${what}: ${errText(err)}`);
  return null;
};

export async function restoreChats() {
  const saved = await readFile(RESTORE, 'utf8')
    .then(parseSaved)
    .catch(() => null);
  if (!saved) return null;
  hub.unrestored = saved.chats.slice();
  hub.unstarted = saved.fresh.slice();
  await Promise.all(
    saved.chats.map(async (s) => {
      const chat = await Promise.resolve()
        .then(() => {
          resolveRoute(s.sessionId, s.provider, s.runtime);
          return openSaved(s.sessionId);
        })
        .catch(notOpened(`chat ${s.sessionId}`));
      if (!chat) return;
      hub.unrestored = hub.unrestored.filter((u) => u !== s);
      const job = runs.jobOfSession(s.sessionId);
      if (job) runs.update(job.id, { chatId: chat.id });
      const build = runs.list().find((r) => r.kind === 'build' && r.state !== 'done' && r.sessionId === s.sessionId);
      if (build) runs.update(build.id, { chatId: chat.id });
      if (s.crons.length) chat.wakeups.restore(s.crons);
      goOnOrWait(chat, s);
    }),
  );
  await Promise.all(
    saved.fresh.map((f) =>
      openFresh(f).then(
        () => (hub.unstarted = hub.unstarted.filter((u) => u !== f)),
        notOpened(`the new chat ${f.id}`),
      ),
    ),
  );
  await rm(RESTORE, { force: true });
  // A run has no chat to go on in after a restart; a job run stays while its chat came back or it waits for review.
  const sessions = new Set([...live.values()].map(({ chat }) => chat.state.session.sessionId));
  const jobs = runs
    .list()
    .filter(
      (r) =>
        (r.kind === 'job' && r.review === 'pending') ||
        ((r.kind === 'job' || r.kind === 'build') && sessions.has(r.sessionId)),
    )
    .map((r) => r.id);
  runs.endExcept(jobs, 'Mekk restarted');
  // A build run between two steps sends its next one.
  for (const { chat } of live.values()) chat.build?.kick();
  saveSoon();
  return (saved.view && bySession(saved.view)) || null;
}
