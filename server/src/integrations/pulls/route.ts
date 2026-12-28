import { NotFound, parseObject } from '../../../../shared/node/http.js';
import type { PullRequestDetail, PullReview, ReviewFindings } from '../../../../shared/protocol.js';
import { git } from '../../workspace/git.js';
import { beginMerge } from '../../workspace/history/actions.js';
import { defaultBranch, failedLog, knownPr, listPrs, repoKey } from '../github.js';
import { allPulls, recentFolders } from './all.js';
import { detail, headOf, shownDetail } from './detail.js';
import { changeDraft, type Draft, isDraftAct, readDraft, updateDraft } from './draft.js';
import { commitOfPull, fileOf, isOwnAct, ownAct, reviewersOf } from './own.js';
import { fixPrompt, openPrompt, solvePrompt, wishesOf } from './prompts.js';
import { merge, review, send } from './send.js';
import { standOf } from './stand.js';
import { keepWay, wayOf } from './way.js';
import { inOrder, reviewOf } from './words.js';

const PREFETCH = 5;
const MOST_LOGS = 3;

export type Uses = {
  // Makes a folder of its own for a pull request (pullFolder.ts).
  folder: (cwd: string, number: number) => Promise<string>;
  // Whether what is on the main branch can go to customers (deploy/deploy.ts).
  goesLive: (cwd: string) => Promise<boolean>;
  // The chat the page belongs to, and whether a chat is at work.
  chat: { id: string; sessionId: string | null };
  running: (chat: string, session: string | null) => boolean;
  findings: (target: string) => Promise<ReviewFindings | null>;
  // The folders of the open sessions, whose projects the list is about with those of your latest ones.
  projects: () => string[];
};

export async function github(cwd: string, method: string, url: URL, readBody: () => Promise<string>, uses: Uses) {
  const { pathname } = url;
  const [, , , what, n, action] = pathname.split('/');
  const fresh = url.searchParams.has('fresh');
  const lists: Record<string, () => Promise<unknown>> = {
    pulls: async () => allPulls(uses.projects(), await recentFolders(), fresh),
    people: () => reviewersOf(cwd),
    prs: () => prList(cwd, fresh),
  };
  if (method === 'GET' && Object.hasOwn(lists, what)) return lists[what]();
  if (what !== 'pr' || !/^\d+$/.test(n ?? '')) throw new NotFound(`Unknown GitHub route ${pathname}`);
  if (method === 'GET' && action === 'head') return look(cwd, n);
  if (method === 'GET' && action === 'file') return fileOf(cwd, url.searchParams);
  if (method === 'GET' && action === 'commit') return commitOfPull(cwd, url.searchParams);
  if (method === 'GET' && !action) return page(cwd, n, uses);
  if (method !== 'POST') throw new NotFound(`Unknown GitHub route ${pathname}`);
  return prAction(cwd, n, action, parseObject(await readBody()), uses);
}

// What an open page looks for: newer commits, and what you did to your review on another device.
async function look(cwd: string, n: string) {
  const [head, { changed }] = await Promise.all([headOf(cwd, Number(n)), readDraft(repoKey(cwd), n)]);
  return { ...head, changed };
}

async function prList(cwd: string, fresh: boolean) {
  const prs = await listPrs(cwd, fresh);
  // Only the PR view reads details, so only its list loads them ahead.
  for (const p of prs.filter((p) => p.reviewRequested).slice(0, PREFETCH))
    detail(cwd, p.number).catch(() => {
      // A failed prefetch is loaded again when the PR is opened.
    });
  return prs;
}

async function reviewNow(
  cwd: string,
  n: string,
  d: PullRequestDetail,
  draft: Draft,
  { findings, running }: Uses,
  pr = knownPr(cwd, Number(n)),
): Promise<PullReview> {
  const [found, way] = await Promise.all([findings(n), wayOf(repoKey(cwd))]);
  return reviewOf(d, draft, { pr, found, running, now: Date.now(), way });
}

async function page(cwd: string, n: string, uses: Uses): Promise<PullRequestDetail> {
  // The words need to know whose it is, which only the list says.
  if (!knownPr(cwd, Number(n))) await listPrs(cwd).catch(() => []);
  const [d, draft] = await Promise.all([detail(cwd, Number(n)), readDraft(repoKey(cwd), n)]);
  const review = await reviewNow(cwd, n, d, draft, uses);
  return { ...inOrder(d, draft), review, stand: standOf(d, knownPr(cwd, Number(n))?.review) };
}

async function change(cwd: string, n: string, uses: Uses, to: (draft: Draft, d: PullRequestDetail) => Draft) {
  const d = await shownDetail(cwd, Number(n));
  const draft = await updateDraft(repoKey(cwd), n, (cur) => to(cur, d));
  return reviewNow(cwd, n, d, draft, uses);
}

async function sent(cwd: string, n: string, body: Record<string, unknown>, uses: Uses) {
  const [pr, d] = [knownPr(cwd, Number(n)), await shownDetail(cwd, Number(n))];
  await send(cwd, n, body);
  return reviewNow(cwd, n, d, await readDraft(repoKey(cwd), n), uses, pr);
}

async function openPull(cwd: string, n: string) {
  const pr = (await listPrs(cwd)).find((p) => p.number === Number(n));
  if (!pr) throw new NotFound(`Pull request #${n} is not open`);
  return pr;
}

async function checkoutOf(cwd: string, branch: string) {
  const blocks = (await git(cwd, ['worktree', 'list', '--porcelain'])).split('\n\n');
  const hit = blocks.find((b) => b.split('\n').includes(`branch refs/heads/${branch}`));
  return hit?.match(/^worktree (.+)$/m)?.[1];
}

const folderOf = async (cwd: string, { branch, number }: { branch: string; number: number }, { folder }: Uses) =>
  (await checkoutOf(cwd, branch).catch(() => undefined)) ?? folder(cwd, number);

// A chat that solves the conflicts with the branch it goes into. With `self` the merge is begun in the folder, and you
// choose the lines on the Changes page.
async function solveChat(cwd: string, n: string, body: Record<string, unknown>, uses: Uses) {
  const [pr, d] = await Promise.all([openPull(cwd, n), detail(cwd, Number(n))]);
  const dir = await folderOf(cwd, pr, uses);
  const base = d.base || (await defaultBranch(cwd));
  if (body.self !== true) return { cwd: dir, text: solvePrompt(pr, base) };
  await beginMerge(dir, base);
  return { cwd: dir, text: '' };
}

// A chat that repairs one check, or all that failed, and does what reviewers ask for.
async function fixChat(cwd: string, n: string, body: Record<string, unknown>, uses: Uses) {
  const [pr, d] = await Promise.all([openPull(cwd, n), detail(cwd, Number(n))]);
  const name = String(body.name ?? '');
  const failed = name
    ? [{ name, url: String(body.url ?? '') }]
    : d.checks.filter((c) => c.state === 'failure').map(({ name, url }) => ({ name, url }));
  const wishes = wishesOf(d);
  if (!failed.length && !wishes.length) throw new Error('No check failed, and nobody asks for changes');
  const logs = await Promise.all(failed.slice(0, MOST_LOGS).map((c) => failedLog(cwd, c.url)));
  const checks = failed.map((c, i) => ({ name: c.name, log: logs[i] }));
  return { cwd: await folderOf(cwd, pr, uses), text: fixPrompt(pr, checks, wishes) };
}

async function openChat(cwd: string, n: string, { folder }: Uses) {
  const pr = await openPull(cwd, n);
  return { cwd: await folder(cwd, pr.number), text: openPrompt(pr) };
}

async function prAction(cwd: string, n: string, action = '', body: Record<string, unknown>, uses: Uses) {
  if (isDraftAct(action)) return change(cwd, n, uses, (draft, d) => changeDraft(draft, action, body, d));
  if (action === 'asked') {
    const asked = { at: Date.now(), chat: uses.chat.id, session: uses.chat.sessionId };
    return change(cwd, n, uses, (draft) => ({ ...draft, asked }));
  }
  if (action === 'send') return sent(cwd, n, body, uses);
  if (action === 'review') return review(cwd, n, body);
  if (action === 'way') {
    await keepWay(repoKey(cwd), body.method);
    return change(cwd, n, uses, (draft) => draft);
  }
  if (action === 'merge') return merge(cwd, n, body, uses.goesLive);
  if (isOwnAct(action)) return ownAct(cwd, n, action, body);
  if (action === 'fix') return fixChat(cwd, n, body, uses);
  if (action === 'solve') return solveChat(cwd, n, body, uses);
  if (action === 'open') return openChat(cwd, n, uses);
  throw new NotFound(`Unknown GitHub route ${action}`);
}
