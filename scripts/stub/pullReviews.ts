// Your reviews in the stub, kept in memory and worked out by the server's own rules.
import { changeDraft, type Draft, isDraftAct, noDraft, nowSeen } from '../../server/src/integrations/pulls/draft';
import { inOrder, reviewOf } from '../../server/src/integrations/pulls/words';
import { findingKey } from '../../server/src/session/build/findings';
import type { PullEvent, PullRequest, PullRequestDetail, ReviewFindings } from '../../shared/protocol';
import { GIFT_FINDINGS } from './giftCards';

const READS_FOR = 6000;
const drafts = new Map<number, Draft>();
const left = new Set<string>();
let offline = false;

export function forgetReviews() {
  drafts.clear();
  left.clear();
}
export const setOffline = (on: boolean) => {
  offline = on;
};
export const changedAt = (n: number) => draftOf(n).changed;
const draftOf = (n: number) => drafts.get(n) ?? noDraft();
export const askedBefore = (n: number) =>
  drafts.set(n, { ...draftOf(n), asked: { at: Date.now() - READS_FOR, chat: 'c1', session: null } });

// Only #7 has something to find, some seconds after the agent was asked.
export function foundIn(target: string): ReviewFindings | null {
  const { asked } = draftOf(Number(target));
  if (target !== '7' || !asked || Date.now() - asked.at < READS_FOR) return null;
  const findings = GIFT_FINDINGS.filter((f) => !left.has(findingKey(f)));
  return {
    repo: '/repo',
    target,
    at: asked.at + 1,
    findings,
    done: GIFT_FINDINGS.length - findings.length,
    chat: 'c1',
  };
}

export function leaveFinding(body: string) {
  const { target = '', key = '' } = JSON.parse(body || '{}') as { target?: string; key?: string };
  left.add(key);
  return foundIn(target);
}

const review = (n: number, d: PullRequestDetail, pr: PullRequest) =>
  reviewOf(d, draftOf(n), {
    pr: { ...pr, reviewRequested: pr.reviewRequested && !draftOf(n).sent },
    found: foundIn(String(n)),
    running: () => true,
    now: Date.now(),
  });

export const reviewed = (n: number, d: PullRequestDetail, pr: PullRequest) => ({
  ...inOrder(d, draftOf(n)),
  review: review(n, d, pr),
});

function send(n: number, body: string, d: PullRequestDetail) {
  const { event, sha, text } = JSON.parse(body) as { event: PullEvent; sha: string; text: string };
  const { seen } = draftOf(n);
  if (sha !== d.sha || (seen && seen.sha !== sha))
    throw new Error('Nothing was sent: there are commits you have not read');
  const { failed: _, ...draft } = { ...nowSeen(draftOf(n), d), text };
  if (offline) {
    const failed = { why: 'away' as const, event, text: 'GitHub does not answer. Your review is kept.' };
    drafts.set(n, { ...draft, failed });
    // Retry gets through.
    offline = false;
    return;
  }
  drafts.set(n, { ...draft, text: '', comments: [], sent: { event, at: Date.now(), sha } });
}

export function reviewWrite(n: number, action: string, body: string, d: PullRequestDetail, pr: PullRequest) {
  try {
    if (isDraftAct(action)) drafts.set(n, changeDraft(draftOf(n), action, JSON.parse(body || '{}'), d));
    else if (action === 'asked') drafts.set(n, { ...draftOf(n), asked: { at: Date.now(), chat: 'c1', session: null } });
    else if (action === 'send') send(n, body, d);
    else return null;
  } catch (err) {
    return { body: { error: (err as Error).message }, status: 500 };
  }
  drafts.set(n, { ...draftOf(n), changed: Date.now() });
  return { body: review(n, d, pr), status: 200 };
}
