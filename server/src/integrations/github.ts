import type { BranchPr, CheckState, PullRequest } from '../../../shared/protocol.js';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { execText } from '../execText.js';
import type { ProviderLogin } from '../agent/types.js';
import { defaultBase } from '../workspace/git.js';

const LIST =
  'number,title,author,headRefName,isDraft,reviewDecision,statusCheckRollup,updatedAt,url,headRefOid,additions,deletions,mergeable';
const CLOSED = 'number,title,author,headRefName,isDraft,state,updatedAt,url,headRefOid,additions,deletions';
// Your own that are over, for each project.
const MOST_CLOSED = '5';
const lists = new Map<string, { at: number; prs: PullRequest[] }>();
const refreshing = new Map<string, Promise<PullRequest[]>>();
const keys = new Map<string, string>();

// Worktrees of one repo share a key, so their chats share one PR list and detail cache.
export function repoKey(cwd: string) {
  let k = keys.get(cwd);
  if (k !== undefined) return k;
  k = cwd;
  try {
    const gitdir = readFileSync(path.join(cwd, '.git'), 'utf8')
      .match(/^gitdir: (.+)$/m)?.[1]
      .trim();
    if (gitdir) {
      const dir = path.resolve(cwd, gitdir);
      k = path.dirname(path.resolve(dir, readFileSync(path.join(dir, 'commondir'), 'utf8').trim()));
    }
  } catch {
    // .git is a folder or missing, so this is no linked worktree: the folder is its own key.
  }
  keys.set(cwd, k);
  return k;
}

// biome-ignore lint/style/noProcessEnv: gh inherits the server's environment
const ENV = { ...process.env, GH_NO_UPDATE_NOTIFIER: '1', GH_PROMPT_DISABLED: '1' };

const SIGNED_OUT = 'The GitHub CLI is not logged in. Run: gh auth login';
export const signedOut = (err: unknown) => (err as Error).message === SIGNED_OUT;

export async function gh(cwd: string, ...args: string[]) {
  try {
    return await execText('gh', args, { cwd, maxBuffer: 64 * 1024 * 1024, env: ENV, timeout: 60_000 });
  } catch (err) {
    throw new Error(ghProblem((err as Error).message));
  }
}

// What gh said, in words that name what to do.
export function ghProblem(text: string) {
  if (text === 'gh is not installed') return 'The GitHub CLI is not installed. Install it with: brew install gh';
  // First, as gh names its login for a remote on another host too.
  if (/no git remotes|not a git repository|none of the git remotes/i.test(text))
    return 'This folder has no GitHub remote';
  return /gh auth login|not logged in/i.test(text) ? SIGNED_OUT : text;
}

export type Check = {
  conclusion?: string;
  state?: string;
  status?: string;
  name?: string;
  context?: string;
  detailsUrl?: string;
  targetUrl?: string;
};

export const checkState = (c: Check): CheckState => {
  const v = (c.conclusion || c.state || c.status || '').toUpperCase();
  if (['SUCCESS', 'NEUTRAL', 'SKIPPED'].includes(v)) return 'success';
  if (['FAILURE', 'ERROR', 'CANCELLED', 'TIMED_OUT', 'ACTION_REQUIRED', 'STARTUP_FAILURE'].includes(v))
    return 'failure';
  return 'pending';
};

function rollup(checks: Check[] = []): CheckState {
  const states = checks.map(checkState);
  if (!states.length) return 'none';
  return states.includes('failure') ? 'failure' : states.includes('pending') ? 'pending' : 'success';
}

const list = async (cwd: string, ...extra: string[]) =>
  JSON.parse(await gh(cwd, 'pr', 'list', '--json', LIST, '--limit', '30', ...extra));

// Bumped when a PR changes here, so a list fetched before it is not stored.
const generation = new Map<string, number>();
// The agent host keeps its own lists for PR check chips; the server tells it of each change through this.
let tellHost: (cwd: string) => void = () => {
  // No host listens until onPrsChanged sets one.
};
export const onPrsChanged = (fn: (cwd: string) => void) => {
  tellHost = fn;
};

export const forgetPrs = (cwd: string) => {
  generation.set(repoKey(cwd), (generation.get(repoKey(cwd)) ?? 0) + 1);
  lists.delete(repoKey(cwd));
  refreshing.delete(repoKey(cwd));
  polled.delete(repoKey(cwd));
  closed.delete(repoKey(cwd));
  tellHost(cwd);
};

async function fetchList(cwd: string): Promise<PullRequest[]> {
  const gen = generation.get(repoKey(cwd));
  const [all, mine, requested] = await Promise.all([
    list(cwd),
    list(cwd, '--author', '@me'),
    list(cwd, '--search', 'user-review-requested:@me'),
  ]);
  const byNumber = new Map<number, PullRequest>();
  for (const p of [...all, ...mine, ...requested]) {
    byNumber.set(p.number, {
      number: p.number,
      title: p.title,
      author: p.author?.login ?? '',
      branch: p.headRefName,
      draft: p.isDraft,
      review: p.reviewDecision ?? '',
      checks: rollup(p.statusCheckRollup),
      updatedAt: p.updatedAt,
      url: p.url,
      sha: p.headRefOid ?? '',
      additions: p.additions,
      deletions: p.deletions,
      mine: mine.some((m: { number: number }) => m.number === p.number),
      reviewRequested: requested.some((m: { number: number }) => m.number === p.number),
      repo: repoKey(cwd),
      ...(p.mergeable === 'CONFLICTING' && { conflicts: true as const }),
    });
  }
  const prs = [...byNumber.values()].sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
  if (gen !== generation.get(repoKey(cwd))) return prs;
  lists.set(repoKey(cwd), { at: Date.now(), prs });
  return prs;
}

function refresh(cwd: string) {
  let p = refreshing.get(repoKey(cwd));
  if (!p) {
    const mine: Promise<PullRequest[]> = fetchList(cwd).finally(
      () => refreshing.get(repoKey(cwd)) === mine && refreshing.delete(repoKey(cwd)),
    );
    p = mine;
    refreshing.set(repoKey(cwd), mine);
  }
  return p;
}

// old: how long a list is good before it is read again.
export function listPrs(cwd: string, fresh = false, old = 30_000): Promise<PullRequest[]> {
  const hit = lists.get(repoKey(cwd));
  if (fresh || !hit) return refresh(cwd);
  if (Date.now() - hit.at > old)
    refresh(cwd).catch(() => {
      // The cached list is served; a failed refresh is tried again on the next call.
    });
  return Promise.resolve(hit.prs);
}

type ClosedPull = {
  number: number;
  title: string;
  author: { login?: string } | null;
  headRefName: string;
  isDraft: boolean;
  state: 'MERGED' | 'CLOSED';
  updatedAt: string;
  url: string;
  headRefOid?: string;
  additions: number;
  deletions: number;
};
const closed = new Map<string, { at: number; prs: PullRequest[] }>();
const CLOSED_FOR = 5 * 60_000;

// Your own that were merged or closed last.
export async function closedPrs(cwd: string, fresh = false, old = CLOSED_FOR): Promise<PullRequest[]> {
  const hit = closed.get(repoKey(cwd));
  if (hit && !fresh && Date.now() - hit.at < old) return hit.prs;
  const flags = ['--author', '@me', '--state', 'closed', '--limit', MOST_CLOSED];
  const out = JSON.parse(await gh(cwd, 'pr', 'list', '--json', CLOSED, ...flags)) as ClosedPull[];
  const prs = out.map((p) => ({
    number: p.number,
    title: p.title,
    author: p.author?.login ?? '',
    branch: p.headRefName,
    draft: p.isDraft,
    review: '',
    checks: 'none' as const,
    updatedAt: p.updatedAt,
    url: p.url,
    sha: p.headRefOid ?? '',
    additions: p.additions,
    deletions: p.deletions,
    mine: true,
    reviewRequested: false,
    repo: repoKey(cwd),
    state: p.state,
  }));
  closed.set(repoKey(cwd), { at: Date.now(), prs });
  return prs;
}

let viewer: { login: Promise<string>; of: number } | undefined;
// Your name on GitHub, which another sign-in changes.
export function viewerName(cwd: string) {
  if (viewer?.of !== logins) {
    const entry = { of: logins, login: gh(cwd, 'api', 'user', '--jq', '.login').then((s) => s.trim()) };
    viewer = entry;
    entry.login.catch(() => {
      if (viewer === entry) viewer = undefined;
    });
  }
  return viewer.login.catch(() => '');
}

// A pull request as the last list had it, without asking GitHub.
export const knownPr = (cwd: string, n: number) => lists.get(repoKey(cwd))?.prs.find((p) => p.number === n);

export async function branchPrs(cwd: string): Promise<BranchPr[]> {
  const prs = await listPrs(cwd).catch(() => []);
  return prs.map((p) => ({ branch: p.branch, number: p.number, url: p.url, state: p.draft ? 'draft' : 'open' }));
}

let logins = 0;
// Another value once a pull request changed here or somebody signed in, so what GitHub said before is old.
export const prsVersion = (cwd: string) => `${logins}:${generation.get(repoKey(cwd)) ?? 0}`;

// GitHub's own sign-in. It gives a code to type on its page.
export const githubLogin: ProviderLogin = {
  id: 'github',
  name: 'GitHub',
  state: 'lost',
  run: {
    cmd: ['gh', 'auth', 'login', '-h', 'github.com', '-w', '--skip-ssh-key'],
    paste: false,
    done: () => {
      logins += 1;
    },
  },
};

// The project's default branch, from GitHub when the clone does not say it.
export async function defaultBranch(cwd: string) {
  const known = await defaultBase(cwd, undefined, '');
  if (known) return known.replace(/^origin\//, '');
  const said = await gh(cwd, 'repo', 'view', '--json', 'defaultBranchRef').catch(() => '{}');
  return (JSON.parse(said) as { defaultBranchRef?: { name?: string } }).defaultBranchRef?.name || 'main';
}

type BranchPull = {
  number: number;
  state: string;
  baseRefName: string;
  headRefOid: string;
  isCrossRepository: boolean;
};

// The open pull request of a branch, else the one that was merged with `head` as its last commit.
export async function pullOfBranch(cwd: string, branch: string, head: string) {
  const fields = 'number,state,baseRefName,headRefOid,isCrossRepository';
  const out = await gh(cwd, 'pr', 'list', '--head', branch, '--state', 'all', '--json', fields);
  const own = (JSON.parse(out) as BranchPull[]).filter((p) => !p.isCrossRepository);
  const hit = own.find((p) => p.state === 'OPEN') ?? own.find((p) => p.state === 'MERGED' && p.headRefOid === head);
  return hit && { number: hit.number, base: hit.baseRefName, merged: hit.state === 'MERGED' };
}

const polled = new Map<string, number>();

export function prChecks(cwd: string, number: number, changed: () => void): CheckState | undefined {
  if (Date.now() - (polled.get(repoKey(cwd)) ?? 0) > 5 * 60_000) {
    polled.set(repoKey(cwd), Date.now());
    refresh(cwd).then(changed, () => {
      // The last list keeps serving; the next poll after 5 min tries again.
    });
  }
  return lists.get(repoKey(cwd))?.prs.find((p) => p.number === number)?.checks;
}

// The log of a failed check that ran on GitHub, by the address of the check. Empty without one.
export async function failedLog(cwd: string, url: string) {
  const [, run, job] = /\/actions\/runs\/(\d+)(?:\/job\/(\d+))?/.exec(url) ?? [];
  if (!run) return '';
  return gh(cwd, 'run', 'view', ...(job ? ['--job', job] : [run]), '--log-failed').catch(() => '');
}

export type Issue = { number: number; title: string; url: string; updatedAt: string };

export async function listIssues(cwd: string): Promise<Issue[]> {
  return JSON.parse(
    await gh(cwd, 'issue', 'list', '--assignee', '@me', '--json', 'number,title,url,updatedAt', '--limit', '30'),
  );
}

export type MergedPr = { number: number; head: string; commits: string[] };

// The last merged pull requests from a branch of this name, with the commits each one had.
export async function mergedPrs(cwd: string, branch: string): Promise<MergedPr[]> {
  const fields = 'number,headRefOid,commits';
  const out = await gh(cwd, 'pr', 'list', '--head', branch, '--state', 'merged', '--json', fields, '--limit', '5');
  return (JSON.parse(out) as Array<{ number: number; headRefOid: string; commits: { oid: string }[] }>).map((p) => ({
    number: p.number,
    head: p.headRefOid,
    commits: p.commits.map((c) => c.oid),
  }));
}

// The commits at which pull requests of the branch were merged.
export async function mergedPrTips(cwd: string, branch: string) {
  const out = await gh(
    cwd,
    'pr',
    'list',
    '--head',
    branch,
    '--state',
    'merged',
    '--json',
    'headRefOid',
    '--limit',
    '5',
  );
  return (JSON.parse(out) as { headRefOid: string }[]).map((p) => p.headRefOid);
}

export async function prForBranch(cwd: string, branch: string): Promise<string | undefined> {
  try {
    return JSON.parse(await gh(cwd, 'pr', 'view', branch, '--json', 'url')).url;
  } catch (err) {
    if (/no pull requests? found/i.test((err as Error).message)) return undefined;
    throw err;
  }
}

type Extra = { draft?: boolean; reviewers?: string[] };
export async function openPr(
  cwd: string,
  branch: string,
  base: string,
  title: string,
  body: string,
  extra: Extra = {},
) {
  const asked = (extra.reviewers ?? []).flatMap((name) => ['--reviewer', name]);
  const flags = [...(extra.draft ? ['--draft'] : []), ...asked];
  const text = ['--title', title, '--body', body, ...flags];
  const out = await gh(cwd, 'pr', 'create', '--head', branch, '--base', base, ...text);
  forgetPrs(cwd);
  return out.trim().split('\n').pop() ?? '';
}
