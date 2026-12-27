import { errText } from '../../../shared/util.js';
import { untilTime } from '../../../shared/account.js';
import { limitedUntil, signedIn } from '../../../server/src/agent/claude/accounts.js';
import { ACCOUNT_OF } from '../calendar/calendar.js';
import type { Profile } from '../core/db.js';

const NAMES: Record<Profile, string> = { work: 'Work', personal: 'Personal' };

// Google answered none of the calls of a run.
export class NoAnswer extends Error {}

export type Why = { why: string; full: boolean };

// Why a read threw, as the page says it. The raw error is for the log.
export function whyOf(profile: Profile, err: unknown, now = Date.now()): Why {
  const account = ACCOUNT_OF[profile];
  const until = limitedUntil(account);
  if (until > now) return { why: `${NAMES[profile]} is full until ${untilTime(until, now)}`, full: true };
  if (!signedIn(account) || /\b401\b|authentication|oauth token|\/login/i.test(errText(err)))
    return { why: `${NAMES[profile]} is signed out`, full: false };
  return { why: err instanceof NoAnswer ? err.message : 'Something went wrong', full: false };
}

type Block = { type?: string; id?: string; name?: string; tool_use_id?: string; content?: unknown; is_error?: boolean };

const REFUSED = /not found|permission|access/i;

// Follows the Google calls of a run. A file that is not there or not shared is an answer too.
export function googleCalls() {
  const calls = new Map<string, string>();
  const answered = new Set<string>();
  const failed = new Set<string>();
  const seeBlock = (b: Block) => {
    if (b.type === 'tool_use' && b.id && b.name?.includes('_Google_'))
      calls.set(b.id, b.name.includes('_Calendar_') ? 'Google Calendar' : 'Google Drive');
    const service = b.type === 'tool_result' && calls.get(b.tool_use_id ?? '');
    if (service) (b.is_error && !REFUSED.test(JSON.stringify(b.content ?? '')) ? failed : answered).add(service);
  };
  return {
    see(m: { type: string; message?: unknown }) {
      const content = (m.message as { content?: unknown } | undefined)?.content;
      if (Array.isArray(content)) for (const b of content as Block[]) seeBlock(b);
    },
    check() {
      for (const service of failed) if (!answered.has(service)) throw new NoAnswer(`${service} did not answer`);
    },
  };
}
