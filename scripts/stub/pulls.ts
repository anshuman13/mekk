// The stub's pull requests: #7 is the one Alan asks you to review (giftCards.ts), #6 has a failed check and a long
// review, #8 passes and #9 has no checks. One you open is #12.
// A merged one leaves the list, until POST /stub/git starts again.
import { withPatch } from '../../server/src/integrations/pulls/detail';
import { groupOf } from '../../server/src/integrations/pulls/all';
import { momentsOf, peopleOf } from '../../server/src/integrations/pulls/moments';
import { fixPrompt, openPrompt, solvePrompt, wishesOf } from '../../server/src/integrations/pulls/prompts';
import { standOf } from '../../server/src/integrations/pulls/stand';
import type { CheckState, PullList, PullRequest, PullRequestDetail, PullRow } from '../../shared/protocol';
import { giftDetail, giftPull, resetGift, setGift } from './giftCards';
import { askedBefore, changedAt, forgetReviews, reviewed, reviewWrite, setOffline } from './pullReviews';

const HOUR = 3_600_000;
const oid = (hash: string) => hash.padEnd(40, '0');
const RUN = 'https://github.com/o/r/actions/runs/71/job';

const pull = (number: number, title: string, branch: string, checks: CheckState, hours: number): PullRequest => ({
  number,
  title,
  author: 'me',
  branch,
  draft: false,
  review: '',
  checks,
  updatedAt: new Date(Date.now() - hours * HOUR).toISOString(),
  url: `https://github.com/o/r/pull/${number}`,
  sha: oid('def5678'),
  additions: 12,
  deletions: 4,
  mine: true,
  reviewRequested: false,
  repo: '/repo',
});

let opened: { pr: PullRequest; body: string } | undefined;
const merged = new Set<number>();

export function resetPulls(done?: number) {
  opened = undefined;
  merged.clear();
  if (done) merged.add(done);
}
const STATES = ['away', 'offline', 'long', 'many', 'commits', 'found', 'mine', 'checks'];
// Starts the pull requests over, with any of STATES.
export function setPulls(body: string) {
  const words = body.split(/\s+/).filter(Boolean);
  if (words.some((w) => !STATES.includes(w))) return `body: ${STATES.join(', ')} or nothing`;
  // More commits come to what you read, so your review stays.
  if (words[0] !== 'commits') {
    resetPulls();
    resetGift();
    forgetReviews();
  }
  setOffline(words.includes('offline'));
  setAway(words.includes('away'));
  setGift(words);
  if (words.includes('found')) askedBefore(7);
  return null;
}
export function openPull(title: string, body: string, branch: string) {
  opened = { pr: pull(12, title, branch, 'pending', 0), body };
  return 12;
}
export const mergedPull = (branch: string) => all().find((p) => p.branch === branch && merged.has(p.number))?.number;
export const pulls = () => all().filter((p) => !merged.has(p.number));

// #10 is in another project and has conflicts, #11 waits, and two are over.
const others = (): PullRequest[] => [
  { ...pull(10, 'Send the receipt by email', 'receipt-mail', 'success', 5), conflicts: true },
  pull(11, 'Round the total at the till', 'round-total', 'pending', 28),
  { ...pull(5, 'Sell bread by the half', 'half-bread', 'none', 96), state: 'MERGED' },
  { ...pull(4, 'Sell day-old bread', 'day-old', 'none', 400), state: 'CLOSED' },
];
let away = false;
export const setAway = (on: boolean) => {
  away = on;
};
const PROJECTS = [
  { dir: '/repo', name: 'repo' },
  { dir: '/bakery-till', name: 'bakery-till' },
];
export function pullList(): PullList {
  if (away) return { pulls: [], projects: [], error: 'GitHub does not answer' };
  const row = (dir: string, project: string) => (p: PullRequest) => ({ ...p, dir, project, ...groupOf(p) });
  const own = all().map((p) => (merged.has(p.number) ? { ...p, state: 'MERGED' as const } : p));
  const rows: PullRow[] = [...own.map(row('/repo', 'repo')), ...others().map(row('/bakery-till', 'bakery-till'))];
  return { pulls: rows, projects: PROJECTS };
}

const all = (): PullRequest[] => [
  ...(opened ? [opened.pr] : []),
  { ...pull(7, 'Sell gift cards', 'gift-cards', 'success', 3), ...giftPull() },
  { ...pull(6, 'Test PR', 'fix-login', 'failure', 26), draft: true, review: 'CHANGES_REQUESTED' },
  pull(8, 'Speed up the e2e suite', 'fast-e2e', 'success', 1),
  { ...pull(9, 'Fix a typo in the readme', 'readme-typo', 'none', 50), author: 'grace', mine: false },
];

const DIFF = `diff --git a/e2e/wait.ts b/e2e/wait.ts
new file mode 100644
--- /dev/null
+++ b/e2e/wait.ts
@@ -0,0 +1,9 @@
+import type { Page } from './page';
+
+// Waits until the page has nothing left to load.
+export async function settled(page: Page, limit = 5000) {
+  const end = Date.now() + limit;
+  while (await page.loading()) {
+    if (Date.now() > end) throw new Error('The page never came to rest');
+  }
+}
diff --git a/e2e/login.spec.ts b/e2e/login.spec.ts
--- a/e2e/login.spec.ts
+++ b/e2e/login.spec.ts
@@ -1,6 +1,6 @@
 import { test } from './test';
-import { sleep } from './sleep';
+import { settled } from './wait';
 
 test('signs in', async ({ page }) => {
   await page.open('/login');
   await page.fill('name', 'ada');
@@ -41,7 +41,6 @@ test('signs in', async ({ page }) => {
   await page.click('Sign in');
-  await sleep(1000);
-  await sleep(1000);
+  await settled(page);
   await page.sees('Welcome back');
 });
-// TODO: a wrong password
+// A wrong password has its own test.
`;

const REVIEW = `The wait itself is right, but the unit test for it fails on a slow machine.

1. \`settled\` reads the clock before the first check, so a slow start uses up the limit.
2. The test sets a limit of 50 ms, which the build machine does not reach.
3. The error does not say which page was still loading.

What I would change:

- Start the clock after the first check
- Give the test a limit of 500 ms
- Put the page's address in the error

The rest looks good to me.`;

const DETAIL: PullRequestDetail = {
  sha: oid('def5678'),
  body: 'The suite waited for a fixed second after each click. It now waits for the page.\n\n- One helper for all waits\n- No fixed sleeps left',
  checks: [
    { name: 'lint', state: 'success', url: `${RUN}/1` },
    { name: 'unit tests', state: 'success', url: `${RUN}/2` },
    { name: 'e2e', state: 'success', url: `${RUN}/3` },
  ],
  reviews: [{ author: 'grace', state: 'APPROVED', body: 'Much faster here too', at: '' }],
  ...withPatch(DIFF, [
    { path: 'e2e/wait.ts', additions: 9, deletions: 0 },
    { path: 'e2e/login.spec.ts', additions: 3, deletions: 4 },
    { path: 'e2e/login.png', additions: 0, deletions: 0 },
  ]),
  commits: [
    { oid: oid('abc1234'), message: 'Wait for the page', author: 'me' },
    { oid: oid('def5678'), message: 'Remove the fixed sleeps', author: 'me' },
  ],
};

const DETAILS: Record<number, PullRequestDetail> = {
  6: {
    ...DETAIL,
    checks: [
      { name: 'lint', state: 'success', url: `${RUN}/1` },
      { name: 'unit tests', state: 'failure', url: `${RUN}/2` },
      { name: 'e2e', state: 'pending', url: `${RUN}/3` },
    ],
    reviews: [
      { author: 'grace', state: 'CHANGES_REQUESTED', body: REVIEW, at: '' },
      { author: 'linus', state: 'APPROVED', body: '', at: '' },
    ],
  },
  8: DETAIL,
  9: { ...DETAIL, body: '', checks: [], reviews: [] },
};

// #9 gets a commit when you send a review of it or merge it the first time, so the page has something new to read.
let pushed = false;
const later = (d: PullRequestDetail): PullRequestDetail => ({
  ...d,
  sha: oid('fed9876'),
  commits: [...d.commits, { oid: oid('fed9876'), message: 'Wait twice as long', author: 'grace' }],
  ...withPatch(d.diff.replace('limit = 5000', 'limit = 10000'), d.files),
});

function plainDetail(n: number): PullRequestDetail | undefined {
  if (n === 7) return giftDetail();
  if ([4, 5, 10, 11].includes(n)) {
    const state = n === 11 ? ('pending' as const) : ('success' as const);
    return { ...DETAIL, reviews: n === 10 ? DETAIL.reviews : [], checks: DETAIL.checks.map((c) => ({ ...c, state })) };
  }
  if (n === 12) return opened && { ...DETAIL, body: opened.body, checks: [], reviews: [] };
  return n === 9 && pushed ? later(DETAILS[n]) : DETAILS[n];
}

const ofList = (n: number) => [...all(), ...others()].find((p) => p.number === n);
const about = (n: number) => {
  const [d, pr] = [plainDetail(n), ofList(n)];
  if (!d || !pr) return null;
  const { title, author, url } = pr;
  const state = merged.has(n) ? ('MERGED' as const) : (pr.state ?? ('OPEN' as const));
  const at = new Date(Date.parse(pr.updatedAt) - 2 * HOUR).toISOString();
  const events = [
    ...(pr.reviewRequested ? [{ event: 'review_requested', who: author, whom: 'me', at }] : []),
    ...(state === 'MERGED'
      ? ['merged', 'head_ref_deleted'].map((event) => ({ event, who: 'me', whom: '', at: new Date().toISOString() }))
      : []),
  ];
  const asked = pr.reviewRequested ? ['me'] : pr.mine && !d.reviews.length ? ['Grace'] : [];
  const more = {
    branch: pr.branch,
    draft: pr.draft,
    conflicts: !!pr.conflicts,
    auto: autos.has(n),
    people: peopleOf(d.reviews, asked, author, 'me'),
    moments: momentsOf({ author, at, commits: d.commits.length }, d.reviews, events, 'main', 'me'),
  };
  return { pr, d: { base: 'main', ...d, state, title, author, url, ...more } };
};
const autos = new Set<number>();
export function pullDetail(n: number): PullRequestDetail | undefined {
  const it = about(n);
  return it ? { ...reviewed(n, it.d, it.pr), stand: standOf(it.d) } : undefined;
}

// Approve and Merge answer as the server does: only for the newest commit.
function toNewest(n: number, action: string, body: string) {
  const { event, sha } = JSON.parse(body || '{}') as { event?: string; sha?: string };
  if (action === 'review' && event !== 'approve') return { body: { ok: true }, status: 200 };
  if (n === 9) pushed = true;
  if (sha === pullDetail(n)?.sha) {
    if (action !== 'merge') return { body: { ok: true }, status: 200 };
    merged.add(n);
    return { body: { ok: true, base: 'main', live: true, removed: true, folder: true }, status: 200 };
  }
  const done = action === 'merge' ? 'merged' : 'approved';
  return { body: { error: `Nothing was ${done}: there are commits you have not read` }, status: 500 };
}

export function pullAct(method: string, path: string, body: string) {
  const [, id, action] = /^\/api\/gh\/pr\/(\d+)\/([\w-]+)$/.exec(path) ?? [];
  const n = Number(id);
  if (n === 9 && action === 'send') pushed = true;
  const it = about(n);
  if (!it) return null;
  if (action === 'head') return { body: { sha: it.d.sha }, status: 200 };
  if (method !== 'POST') return null;
  if (action === 'auto') {
    if (JSON.parse(body).on) autos.add(n);
    else autos.delete(n);
  }
  if (['auto', 'say', 'reply', 'edit', 'close', 'ask-for', 'rerun'].includes(action))
    return { body: { ok: true }, status: 200 };
  if (action === 'review' || action === 'merge') return toNewest(n, action, body);
  return reviewWrite(n, action, body, it.d, it.pr);
}

const LOG = `wait.test.ts > settled > waits for a slow page
Error: The page never came to rest
    at settled (e2e/wait.ts:7:39)
    at e2e/wait.test.ts:12:9

1 failed, 41 passed
Process completed with exit code 1.`;

// The answer to `fix` and `open`: the folder and the prompt of a chat, as the server writes it.
export function pullFix(method: string, path: string, body: string) {
  const [, n, action] = /^\/api\/gh\/pr\/(\d+)\/(fix|open|solve)$/.exec(path) ?? [];
  const pr = ofList(Number(n));
  if (method !== 'POST' || !pr) return null;
  if (action === 'solve') return { cwd: `/repo-${pr.branch}`, text: solvePrompt(pr, 'main') };
  if (action === 'open') return { cwd: `/repo-${pr.branch}`, text: openPrompt(pr) };
  const { name } = JSON.parse(body || '{}') as { name?: string };
  const d = plainDetail(pr.number);
  const failed = d?.checks.filter((c) => (name ? c.name === name : c.state === 'failure')) ?? [];
  const checks = failed.map((c) => ({ name: c.name, log: LOG }));
  return { cwd: `/repo-${pr.branch}`, text: fixPrompt(pr, checks, d ? wishesOf(d) : []) };
}

export const pullHead = (n: number) => ({ sha: pullDetail(n)?.sha, changed: changedAt(n) });
