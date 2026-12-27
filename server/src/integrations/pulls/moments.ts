// Who reviews a pull request and what happened to it, in the words of both apps.
import type { PullMoment, PullPerson, PullRequestDetail } from '../../../../shared/protocol.js';
import { api } from '../deploy/gh.js';

type Reviews = PullRequestDetail['reviews'];
export type PullEventRow = { event: string; who: string; whom: string; at: string };

const KINDS = ['review_requested', 'merged', 'closed', 'reopened', 'head_ref_deleted'];
const PICK = `.[] | select(.event as $e | ${JSON.stringify(KINDS)} | index($e)) | {event, who: (.actor.login // ""), whom: (.requested_reviewer.login // .requested_team.name // ""), at: .created_at}`;

// Without an answer the page still has its reviews.
export async function eventsOf(cwd: string, n: string): Promise<PullEventRow[]> {
  const path = `repos/{owner}/{repo}/issues/${n}/timeline?per_page=100`;
  const out = await api(cwd, ['--paginate', path, '--jq', PICK]).catch(() => '');
  return out
    .split('\n')
    .filter(Boolean)
    .map((l) => JSON.parse(l) as PullEventRow);
}

const SAID: Record<string, { state: PullPerson['state']; text: string }> = {
  APPROVED: { state: 'approved', text: 'Approved' },
  CHANGES_REQUESTED: { state: 'changes', text: 'Changes requested' },
  COMMENTED: { state: 'commented', text: 'Commented' },
};

// Those who are asked, then those who said something. A comment does not take back what they said before.
export function peopleOf(reviews: Reviews, asked: string[], author: string, me: string): PullPerson[] {
  const last = new Map<string, PullPerson>();
  for (const r of reviews) {
    const said = SAID[r.state];
    if (!said || !r.author || r.author === author) continue;
    if (said.state === 'commented' && last.has(r.author)) continue;
    last.set(r.author, { name: r.author, ...said });
  }
  for (const name of asked)
    last.set(name, { name, state: 'waiting', text: name === me ? 'Asked you' : 'Not answered' });
  const rows = [...last.values()].map((p) => (me && p.name === me ? { ...p, you: true as const } : p));
  return rows.sort((a, b) => Number(!!b.you) - Number(!!a.you));
}

type Opened = { author: string; at: string; commits: number };

export function momentsOf(
  { author, at, commits }: Opened,
  reviews: Reviews,
  events: PullEventRow[],
  base: string,
  me: string,
): PullMoment[] {
  const who = (name: string) => (name && name === me ? 'You' : name || 'Somebody');
  const whom = (name: string) => (name && name === me ? 'you' : name || 'somebody');
  const own = `${commits} commit${commits === 1 ? '' : 's'}`;
  const out: PullMoment[] = [
    { kind: 'opened', text: `Opened by ${me && author === me ? 'you' : author} with ${own}`, at },
  ];
  for (const r of reviews) {
    if (r.state === 'APPROVED') out.push({ kind: 'approved', text: `${who(r.author)} approved`, at: r.at });
    if (r.state === 'CHANGES_REQUESTED')
      out.push({ kind: 'changes', text: `${who(r.author)} asked for changes`, at: r.at });
  }
  const has = (event: string) => events.some((e) => e.event === event);
  const into = `merged into ${base}${has('head_ref_deleted') ? ' and removed the branch' : ''}`;
  const said: Record<string, (e: PullEventRow) => Omit<PullMoment, 'at'>> = {
    review_requested: (e) => ({ kind: 'asked', text: `${who(e.who)} asked ${whom(e.whom)} to review` }),
    merged: (e) => ({ kind: 'merged', text: `${who(e.who)} ${into}` }),
    reopened: (e) => ({ kind: 'reopened', text: `${who(e.who)} opened it again` }),
    // A merge closes it too.
    ...(!has('merged') && {
      closed: (e: PullEventRow) => ({ kind: 'closed' as const, text: `${who(e.who)} closed it` }),
    }),
  };
  for (const e of events) if (Object.hasOwn(said, e.event)) out.push({ ...said[e.event](e), at: e.at });
  return out.sort((a, b) => a.at.localeCompare(b.at));
}
