import { verifyLimit } from '../../../server/src/agent/claude/accounts.js';
import { ask, connectedServers } from '../core/claude.js';
import { isProfile } from '../core/db.js';
import { logError } from '../core/once.js';
import { fixWords } from '../jobs/fix.js';
import { stopRun } from '../jobs/jobs.js';
import type { AnswerDeps } from '../thread/answer.js';
import { Failure } from '../thread/seat.js';
import { send, type HubCtx, type Routes } from './http.js';

function asked({ res, url }: HubCtx) {
  const [profile, id] = [url.searchParams.get('profile') ?? '', url.searchParams.get('id') ?? ''];
  if (isProfile(profile) && id) return { profile, id };
  send(res, 400, { error: 'Missing profile or id' });
  return null;
}

export const jobRoutes = (deps: AnswerDeps = { ask, servers: connectedServers, verify: verifyLimit }): Routes => ({
  // Stop on a run that is on its way.
  'POST /jobs/stop': (c) => {
    const at = asked(c);
    if (!at) return;
    const ok = stopRun(at.profile, at.id);
    send(c.res, ok ? 200 : 404, ok ? { ok } : { error: 'It is not running any more' });
  },

  // New words for a routine that failed. The app saves them once you use them.
  'POST /jobs/fix': async (c) => {
    const at = asked(c);
    if (!at) return;
    try {
      const words = await fixWords(c.getDb(), at.profile, at.id, deps);
      send(c.res, words ? 200 : 404, words ? { words } : { error: 'Mordin found no better words' });
    } catch (err) {
      logError('routine fix', err);
      send(c.res, 502, { error: err instanceof Failure ? err.message : 'Mordin could not read the runs' });
    }
  },
});
