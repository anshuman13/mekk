// The words of a pull request and of your review of it, so both apps say the same.
import type {
  MergeWay,
  PullButton,
  PullComment,
  PullEvent,
  PullMerge,
  PullRequest,
  PullRequestDetail,
  PullReview,
  ReviewFindings,
} from '../../../../shared/protocol.js';
import { names } from '../deploy/page.js';
import { changedFiles, type Draft, type KeptComment } from './draft.js';

// What the review is worked out from: the pull request as the list has it, and the chat that reads it for you.
export type About = {
  pr?: Pick<PullRequest, 'mine' | 'reviewRequested' | 'draft' | 'author'>;
  found: ReviewFindings | null;
  running: (chat: string, session: string | null) => boolean;
  now: number;
  way?: MergeWay;
};

// A chat that was just asked is not at work yet.
const STARTS = 20_000;

const plural = (n: number, one: string) => `${n} ${one}${n === 1 ? '' : 's'}`;
const nameOf = (path: string) => path.split('/').pop() ?? path;
export const whereOf = (c: Pick<KeptComment, 'path' | 'line'>) =>
  c.line ? `${nameOf(c.path)}, line ${c.line}` : nameOf(c.path);

const DAY = 24 * 60 * 60_000;
const midnight = (at: number) => new Date(at).setHours(0, 0, 0, 0);
function whenOf(at: number, now: number) {
  const time = new Date(at).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
  const days = Math.round((midnight(now) - midnight(at)) / DAY);
  if (days < 1) return `today at ${time}`;
  if (days === 1) return `yesterday at ${time}`;
  return `on ${new Date(at).toLocaleDateString('en-GB', { day: 'numeric', month: 'long' })}`;
}

const DID: Record<PullEvent, string> = {
  approve: 'approved this',
  request_changes: 'asked for changes',
  comment: 'commented on this',
};

function checksOf({ checks }: PullRequestDetail) {
  const n = (state: string) => checks.filter((c) => c.state === state).length;
  const [failed, running] = [n('failure'), n('pending')];
  if (!checks.length) return { row: '', line: '' };
  if (failed) {
    const row = `${failed} of ${checks.length} failed`;
    return { row, line: checks.length === 1 ? 'the check failed' : `${failed} of ${checks.length} checks failed` };
  }
  if (running) return { row: `${running} running`, line: 'checks still run' };
  return { row: 'All passed', line: checks.length === 1 ? 'the check passed' : 'all checks passed' };
}

// The last word of each reviewer.
function verdicts(d: PullRequestDetail) {
  const last = new Map<string, string>();
  for (const r of d.reviews) if (r.state !== 'COMMENTED' && r.author !== d.author) last.set(r.author, r.state);
  const by = (state: string) => [...last].filter(([, s]) => s === state).map(([who]) => who);
  return { against: by('CHANGES_REQUESTED'), approved: by('APPROVED') };
}

const capital = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

function ownLine(d: PullRequestDetail, draft: boolean) {
  const { against, approved } = verdicts(d);
  const checks = checksOf(d).line;
  const said = against.length
    ? `${names(against)} ${against.length === 1 ? 'asks' : 'ask'} for changes`
    : approved.length
      ? `${names(approved)} approved this`
      : '';
  if (said) return `${said}${checks && ` and ${checks}`}.`;
  const first = draft ? 'This is a draft.' : 'Nobody has reviewed this yet.';
  return checks ? `${first} ${capital(checks)}.` : first;
}

// What the question before a merge says, and whether something stands in the way.
function mergeOf(d: PullRequestDetail, { pr, way = 'squash' }: About): PullMerge | null {
  if (d.state && d.state !== 'OPEN') return null;
  const { against, approved } = verdicts(d);
  const undone = d.checks.some((c) => c.state === 'failure' || c.state === 'pending');
  const said = against.length
    ? `${names(against)} ${against.length === 1 ? 'asks' : 'ask'} for changes.`
    : approved.length
      ? `${names(approved)} approved this.`
      : 'Nobody approved this.';
  const parts = [
    pr?.draft && 'This is a draft.',
    d.checks.length ? `${capital(checksOf(d).line)}.` : 'It has no checks.',
    said,
    `It goes into ${d.base || 'the main branch'}, and its branch is removed.`,
  ];
  return { stops: !!pr?.draft || undone || against.length > 0, text: parts.filter(Boolean).join(' '), way };
}

function lineOf(d: PullRequestDetail, draft: Draft, { pr, now }: About) {
  if (d.state === 'MERGED') return 'Merged';
  if (d.state === 'CLOSED') return 'Closed without a merge';
  if (pr?.mine) return ownLine(d, pr.draft);
  const who = d.author || pr?.author || 'Somebody';
  if (draft.sent?.sha === d.sha) {
    const did = `You ${DID[draft.sent.event]} ${whenOf(draft.sent.at, now)}.`;
    return draft.sent.event === 'approve' ? `${did} ${who} can merge it.` : did;
  }
  if (pr?.reviewRequested) return `${who} asks for your review`;
  return pr?.draft ? `Draft by ${who}` : `By ${who}`;
}

function newerOf(d: PullRequestDetail, draft: Draft) {
  if (!draft.seen || draft.seen.sha === d.sha) return null;
  const files = changedFiles(draft, d);
  const at = d.commits.findIndex((c) => c.oid === draft.seen?.sha);
  const who = d.author || 'Somebody';
  const did =
    at < 0
      ? `${who} replaced the commits after you read it.`
      : `${who} added ${plural(d.commits.length - 1 - at, 'commit')} after you read it.`;
  const now = files.length ? `${files.length} ${files.length === 1 ? 'file is' : 'files are'} different.` : '';
  return { text: `${did} ${now || 'The files are the same.'}`, files };
}

type Reading = { all: number; read: string[]; opened: string[]; long: string[] };

function readingOf(d: PullRequestDetail, draft: Draft): Reading {
  const same = (marks: Record<string, string>) => d.files.filter((f) => f.hash && marks[f.path] === f.hash);
  return {
    all: d.files.length,
    read: same(draft.read)
      .filter((f) => f.shown === undefined)
      .map((f) => f.path),
    opened: same({ ...draft.read, ...draft.opened }).map((f) => f.path),
    long: d.files.filter((f) => f.shown !== undefined).map((f) => f.path),
  };
}

const share = (did: string, n: number, all: number) =>
  all === 1 ? `You have not ${did} the file.` : `You have ${did} ${n || 'none'} of the ${all} files.`;

function summaryOf({ all, read, long }: Reading) {
  if (read.length === all) return all === 1 ? 'You have read the file.' : `You have read all ${all} files.`;
  const cut =
    long.length === 1
      ? ` ${nameOf(long[0])} is too long to show whole.`
      : long.length
        ? ` ${long.length} files are too long to show whole.`
        : '';
  return `${share('read', read.length, all)}${cut}`;
}

function approveOf(r: Reading) {
  if (r.read.length === r.all) return null;
  if (r.read.length) return { title: 'Approve without reading all of it?', text: summaryOf(r) };
  const text = r.all === 1 && r.opened.length ? 'You have opened the file.' : share('opened', r.opened.length, r.all);
  return { title: 'Approve without reading it?', text };
}

const READ: PullButton = { act: 'read', label: 'Read the changes' };

function readButton(r: Reading, newer: boolean): PullButton {
  if (newer) return { act: 'new', label: 'Read the new changes' };
  const seen = new Set([...r.read, ...r.long.filter((f) => r.opened.includes(f))]);
  if (r.all && seen.size === r.all) return { act: 'finish', label: 'Finish the review' };
  return seen.size ? { act: 'on', label: 'Read on' } : READ;
}

function buttonsOf(d: PullRequestDetail, draft: Draft, r: Reading, newer: boolean, mine: boolean, stops: boolean) {
  if (d.state && d.state !== 'OPEN') return { button: null, also: READ };
  const read = readButton(r, newer);
  // Merge anyway is in the menu then.
  if (mine && stops) return { button: read, also: null };
  if (mine) return { button: { act: 'merge' as const, label: 'Merge' }, also: read };
  const over = draft.sent?.sha === d.sha && draft.sent.event !== 'comment' && !draft.comments.length && !newer;
  return { button: over ? null : read, also: null };
}

const shownComment = ({ had, ...c }: KeptComment): PullComment => ({
  ...c,
  where: whereOf(c),
  note: c.gone ? (had ? 'The line is gone' : 'Not in the change') : 'Not sent yet',
});

function agentRow(draft: Draft, { found, running, now }: About) {
  const { asked } = draft;
  const answered = found && (!asked || found.at >= asked.at);
  if (answered) {
    const n = found.findings.length;
    const text = n ? String(n) : found.done ? 'All answered' : 'Nothing';
    return { text, chat: asked?.chat ?? found.chat ?? '' };
  }
  if (!asked) return null;
  const reads = now - asked.at < STARTS || running(asked.chat, asked.session);
  return { text: reads ? 'Reading' : 'No answer', chat: asked.chat };
}

export function reviewOf(d: PullRequestDetail, draft: Draft, about: About): PullReview {
  const reading = readingOf(d, draft);
  const newer = newerOf(d, draft);
  const open = (d.threads ?? []).filter((t) => !t.solved).length;
  const merge = mergeOf(d, about);
  const comments = open + d.reviews.filter((r) => r.body).length + draft.comments.length;
  return {
    sha: d.sha,
    changed: draft.changed,
    mine: about.pr?.mine ?? false,
    line: lineOf(d, draft, about),
    ...buttonsOf(d, draft, reading, !!newer, about.pr?.mine ?? false, !!merge?.stops),
    merge,
    read: reading.read,
    opened: reading.opened,
    newer,
    text: draft.text,
    comments: draft.comments.map(shownComment),
    summary: summaryOf(reading),
    approve: approveOf(reading),
    failed: draft.failed ?? null,
    sent: draft.sent ?? null,
    rows: { checks: checksOf(d).row, comments: comments ? String(comments) : 'None', agent: agentRow(draft, about) },
  };
}

// The files that changed since you read them come first.
export function inOrder(d: PullRequestDetail, draft: Draft): PullRequestDetail {
  const first = new Set(draft.seen?.sha === d.sha ? draft.first : changedFiles(draft, d));
  if (!first.size) return d;
  return { ...d, files: [...d.files.filter((f) => first.has(f.path)), ...d.files.filter((f) => !first.has(f.path))] };
}
