// What goes to GitHub: your review, and a merge. Both only for the commit you read, and a review only once.
import type { MergedPull, MergeWay, PullEvent, PullRequestDetail, PullReview } from '../../../../shared/protocol.js';
import { AWAY, GitHubAway, api } from '../deploy/gh.js';
import { git } from '../../workspace/git.js';
import { defaultBranch, gh, repoKey, signedOut } from '../github.js';
import { changedPull, shownDetail, threadsOf } from './detail.js';
import { type Draft, type KeptComment, nowSeen, readDraft, type Tried, updateDraft } from './draft.js';
import { isWay } from './way.js';
import { whereOf } from './words.js';

const MERGE: Record<MergeWay, string> = { squash: '--squash', merge: '--merge', rebase: '--rebase' };

class NotRead extends Error {}

export function commitOf(body: Record<string, unknown>, done: string) {
  const sha = String(body.sha ?? '');
  if (!/^[0-9a-f]{40}$/i.test(sha))
    throw new Error(`Nothing was ${done}: the app did not say which commit you read. Update the app.`);
  return sha;
}

export function refuse(cwd: string, n: string, done: string): never {
  changedPull(cwd, n);
  throw new NotRead(`Nothing was ${done}: there are commits you have not read`);
}

// The page can show newer commits than the ones you went on with.
export const isSeen = (d: Draft, sha: string) => !d.seen || d.seen.sha === sha;

// Does something for the commit that was read, and nothing when the pull request has a newer one. Gives the branch it
// goes into.
async function onRead(cwd: string, n: string, sha: string, done: string, act: () => Promise<unknown>) {
  let base = '';
  const moved = async () => {
    const now = JSON.parse(await gh(cwd, 'pr', 'view', n, '--json', 'headRefOid,baseRefName'));
    base = now.baseRefName ?? '';
    return now.headRefOid !== sha;
  };
  if (await moved()) refuse(cwd, n, done);
  try {
    await act();
  } catch (err) {
    if (await moved().catch(() => false)) refuse(cwd, n, done);
    throw err;
  }
  changedPull(cwd, n);
  return base;
}

export async function merge(
  cwd: string,
  n: string,
  body: Record<string, unknown>,
  goesLive: (cwd: string) => Promise<boolean>,
): Promise<MergedPull> {
  const how = MERGE[isWay(body.method) ? body.method : 'squash'];
  const sha = commitOf(body, 'merged');
  if (!isSeen(await readDraft(repoKey(cwd), n), sha)) refuse(cwd, n, 'merged');
  const base = await onRead(cwd, n, sha, 'merged', () => gh(cwd, 'pr', 'merge', n, how, '--match-head-commit', sha));
  const [done, main] = await Promise.all([afterMerge(cwd, n), defaultBranch(cwd)]);
  return { ok: true, base, live: base === main && (await goesLive(cwd)), ...done };
}

type Gone = { state: string; headRefName: string; isCrossRepository: boolean };

async function afterMerge(cwd: string, n: string) {
  const none = { removed: false, folder: false };
  const pr: Gone | null = await gh(cwd, 'pr', 'view', n, '--json', 'state,headRefName,isCrossRepository')
    .then(JSON.parse)
    .catch(() => null);
  if (pr?.state !== 'MERGED' || pr.isCrossRepository || !pr.headRefName) return none;
  const no = () => false;
  const [removed, folder] = await Promise.all([
    removeBranch(cwd, pr.headRefName).catch(no),
    goesByItself(cwd, pr.headRefName).catch(no),
  ]);
  return { removed, folder };
}

// Whether Mekk made a folder for the branch, which it removes once the chat there is quiet. One with files that are not
// committed stays.
async function goesByItself(cwd: string, branch: string) {
  const dir = (await git(cwd, ['config', '--get', `branch.${branch}.mekk`])).trim();
  return !!dir && !(await git(dir, ['status', '--porcelain'])).trim();
}

// The branch on GitHub. One of a fork is not ours, and GitHub closes the pull requests that go into a branch that is removed.
async function removeBranch(cwd: string, branch: string) {
  const on = JSON.parse(await gh(cwd, 'pr', 'list', '--base', branch, '--state', 'open', '--json', 'number'));
  if (on.length) return false;
  await gh(cwd, 'api', '-X', 'DELETE', `repos/{owner}/{repo}/git/refs/heads/${branch}`);
  return true;
}

const EVENT: Record<PullEvent, string> = {
  approve: 'APPROVE',
  request_changes: 'REQUEST_CHANGES',
  comment: 'COMMENT',
};
const STATE: Record<PullEvent, string> = {
  approve: 'APPROVED',
  request_changes: 'CHANGES_REQUESTED',
  comment: 'COMMENTED',
};
const isEvent = (e: unknown): e is PullEvent => typeof e === 'string' && Object.hasOwn(EVENT, e);

const post = (cwd: string, path: string, body: object) =>
  api(cwd, ['--method', 'POST', `repos/{owner}/{repo}/pulls/${path}`, '--input', '-'], JSON.stringify(body));

// What an app without the new page sends.
export async function review(cwd: string, n: string, body: Record<string, unknown>) {
  const text = String(body.body ?? '').trim();
  if (!isEvent(body.event)) throw new Error('Review event must be approve, comment or request_changes');
  const event = EVENT[body.event];
  if (body.event === 'approve') {
    const sha = commitOf(body, 'approved');
    await onRead(cwd, n, sha, 'approved', () =>
      post(cwd, `${n}/reviews`, { event, commit_id: sha, ...(text && { body: text }) }),
    );
    return { ok: true };
  }
  if (!text) throw new Error('Write a comment first');
  await post(cwd, `${n}/reviews`, { event, body: text });
  changedPull(cwd, n);
  return { ok: true };
}

type Mine = { viewerDidAuthor: boolean; state: string; body: string; submittedAt: string; commit: { oid: string } };
const MINE = `query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) { pullRequest(number: $number) {
    reviews(last: 50) { nodes { viewerDidAuthor state body submittedAt commit { oid } } }
  } }
}`;
// The clocks of this Mac and of GitHub are not the same.
const CLOCKS = 60_000;

async function landed(cwd: string, n: string, tried: Tried) {
  const out = await api(cwd, [
    ...['graphql', '-f', `query=${MINE}`, '-F', 'owner={owner}', '-F', 'name={repo}', '-F', `number=${n}`],
    ...['--jq', '.data.repository.pullRequest.reviews.nodes'],
  ]);
  return (JSON.parse(out) as Mine[]).some(
    (r) =>
      r.viewerDidAuthor &&
      r.state === STATE[tried.event] &&
      r.commit?.oid === tried.sha &&
      r.body.trim() === tried.body &&
      Date.parse(r.submittedAt) > tried.at - CLOCKS,
  );
}

const isReply = (c: KeptComment) => !!c.reply;

// The text of the review, with the comments that have no line any more.
function bodyOf(event: PullEvent, text: string, comments: KeptComment[]) {
  const loose = comments.filter((c) => !isReply(c) && c.gone).map((c) => `${c.path}, ${lineOf(c)}\n${c.text}`);
  const body = [text.trim(), ...loose].filter(Boolean).join('\n\n');
  // GitHub wants a text with a request for changes.
  return body || (event === 'request_changes' ? 'See the comments on the lines.' : '');
}
const lineOf = (c: KeptComment) => (c.line ? `line ${c.line}` : 'the file');

// What of the draft is left once a review is out: the replies, and what you changed after the try that got there.
function afterReview(d: Draft, went: Tried, at: number): Draft {
  const { tried: _, failed: __, ...rest } = d;
  return {
    ...rest,
    text: d.text.trim() === went.text ? '' : d.text,
    comments: d.comments.filter((c) => isReply(c) || went.comments[c.id] !== c.text),
    sent: { event: went.event, at, sha: went.sha },
  };
}

type At = { cwd: string; repo: string; n: string };

async function sendReview({ cwd, repo, n }: At, draft: Draft, event: PullEvent, sha: string) {
  const own = draft.comments.filter((c) => !isReply(c));
  const body = bodyOf(event, draft.text, own);
  const tried: Tried = {
    event,
    sha,
    text: draft.text.trim(),
    body,
    at: Date.now(),
    comments: Object.fromEntries(own.map((c) => [c.id, c.text])),
  };
  await updateDraft(repo, n, (d) => ({ ...d, tried }));
  const comments = own.filter((c) => !c.gone).map(({ path, line, side, text }) => ({ path, line, side, body: text }));
  await onRead(cwd, n, sha, 'sent', () =>
    post(cwd, `${n}/reviews`, { commit_id: sha, event: EVENT[event], ...(body && { body }), comments }),
  );
  return updateDraft(repo, n, (d) => afterReview(d, tried, Date.now()));
}

async function sendReplies({ cwd, repo, n }: At, draft: Draft, again: boolean) {
  const replies = draft.comments.filter(isReply);
  if (!replies.length) return;
  const threads = await threadsOf(cwd, n);
  for (const c of replies) {
    const thread = threads.find((t) => t.id === c.reply);
    if (!thread) throw new Error(`The comment you answer at ${whereOf(c)} is no longer on GitHub`);
    const there = again && thread.comments.some((o) => o.mine && o.text.trim() === c.text);
    if (!there) await post(cwd, `${n}/comments/${thread.first}/replies`, { body: c.text });
    await updateDraft(repo, n, (d) => ({ ...d, comments: d.comments.filter((o) => o.id !== c.id) }));
  }
}

// Looks for the last try on GitHub, as a timeout does not say whether it got there.
async function settle(at: At, draft: Draft) {
  const { tried } = draft;
  if (!tried) return { draft, landed: null };
  const there = await landed(at.cwd, at.n, tried);
  const after = await updateDraft(at.repo, at.n, (d) => {
    const { tried: _, ...rest } = d;
    return there ? afterReview(d, tried, tried.at) : rest;
  });
  return { draft: after, landed: there ? tried.event : null };
}

const isAway = (err: unknown) => err instanceof GitHubAway || AWAY.test((err as Error).message);

function failure(err: unknown, event: PullEvent): NonNullable<PullReview['failed']> {
  const text = (err as Error).message;
  if (isAway(err)) return { why: 'away', event, text: 'GitHub does not answer. Your review is kept.' };
  if (signedOut(err)) return { why: 'signin', event, text: 'You are signed out of GitHub. Your review is kept.' };
  if (/pending review/i.test(text))
    return {
      why: 'open',
      event,
      text: 'You began a review on GitHub that is not sent. Send or delete it there first. This one is kept.',
    };
  return {
    why: 'refused',
    event,
    text: `GitHub says: ${text.replace(/^gh: /, '').replace(/\.?$/, '.')} Your review is kept.`,
  };
}

const hasReview = (d: Draft, event: PullEvent) =>
  event !== 'comment' || !!d.text.trim() || d.comments.some((c) => !isReply(c));

async function sendAll(at: At, event: PullEvent, sha: string, text: string, d: PullRequestDetail) {
  const { cwd, repo, n } = at;
  const kept = await updateDraft(repo, n, (cur) => ({ ...(cur.seen ? cur : nowSeen(cur, d)), text }));
  if (!isSeen(kept, sha)) refuse(cwd, n, 'sent');
  if (event !== 'approve' && !text.trim() && !kept.comments.length) throw new Error('Write something first');
  // Once the review itself is out, only the replies are left to send.
  let left = event;
  try {
    let { draft, landed: before } = await settle(at, kept);
    if (before !== event || hasReview(draft, 'comment')) {
      if (hasReview(draft, event)) draft = await sendReview(at, draft, event, sha);
      else await onRead(cwd, n, sha, 'sent', async () => undefined);
    }
    left = 'comment';
    await sendReplies(at, draft, !!kept.failed || !!kept.tried);
    await updateDraft(repo, n, ({ failed: _, ...rest }) => ({
      ...rest,
      sent: rest.sent?.sha === sha ? rest.sent : { event, at: Date.now(), sha },
    }));
    changedPull(cwd, n);
  } catch (err) {
    const refused = err instanceof NotRead;
    await updateDraft(repo, n, ({ failed: _, ...rest }) => ({
      ...rest,
      ...(!refused && { failed: failure(err, left) }),
    }));
    if (refused) throw err;
  }
}

const sending = new Map<string, Promise<void>>();

// Two presses, or one on the phone and one on the Mac, send one review.
export async function send(cwd: string, n: string, body: Record<string, unknown>) {
  if (!isEvent(body.event)) throw new Error('Review event must be approve, comment or request_changes');
  const { event } = body;
  const at = { cwd, repo: repoKey(cwd), n };
  const sha = commitOf(body, 'sent');
  const key = `${at.repo}#${n}`;
  const text = typeof body.text === 'string' ? body.text : (await readDraft(at.repo, n)).text;
  const running =
    sending.get(key) ??
    shownDetail(cwd, Number(n))
      .then((d) => sendAll(at, event, sha, text, d))
      .finally(() => {
        sending.delete(key);
      });
  sending.set(key, running);
  await running;
}
