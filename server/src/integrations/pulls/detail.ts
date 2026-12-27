// One pull request with its patch and the comments on its lines, kept until GitHub has something newer.
import type { PullFile, PullRequestDetail, PullSide, PullThread } from '../../../../shared/protocol.js';
import { defaultBranch, forgetPrs, gh, knownPr, repoKey, type Check, checkState, viewerName } from '../github.js';
import { api } from '../deploy/gh.js';
import { safeGit } from '../../workspace/git.js';
import { eventsOf, momentsOf, peopleOf } from './moments.js';
import { cutPatch, filesOf, hashOf, splitPatch } from './patch.js';

type Entry = { updatedAt: string; detail: Promise<PullRequestDetail>; size?: number };
const details = new Map<string, Entry>();
const KEEP = 20;
// Diff text the cached details may hold together, so a few huge PRs do not stay in memory.
const KEEP_CHARS = 8_000_000;
// `gh pr view` names no more files than this.
const MAX_VIEWED = 100;

const key = (cwd: string, n: number | string) => `${repoKey(cwd)}#${n}`;

function trimDetails() {
  let chars = [...details.values()].reduce((n, e) => n + (e.size ?? 0), 0);
  while (details.size > 1 && (details.size > KEEP || chars > KEEP_CHARS)) {
    const next = details.entries().next();
    if (next.done) break;
    const [oldest, entry] = next.value;
    chars -= entry.size ?? 0;
    details.delete(oldest);
  }
}

function load(cwd: string, n: number, updatedAt: string, known?: string) {
  const k = key(cwd, n);
  const d = prDetail(cwd, String(n), known);
  const entry: Entry = { updatedAt, detail: d };
  details.delete(k);
  details.set(k, entry);
  d.then(
    (r) => {
      entry.size = r.diff.length;
      trimDetails();
    },
    () => details.get(k) === entry && details.delete(k),
  );
  trimDetails();
  return d;
}

export function detail(cwd: string, n: number) {
  const pr = knownPr(cwd, n);
  const hit = details.get(key(cwd, n));
  if (pr && hit?.updatedAt === pr.updatedAt) return hit.detail;
  return load(cwd, n, pr?.updatedAt ?? '', pr?.sha);
}

// What the apps show now, for a write that changes only your review.
export const shownDetail = (cwd: string, n: number) => details.get(key(cwd, n))?.detail ?? detail(cwd, n);

export function changedPull(cwd: string, n: number | string) {
  forgetPrs(cwd);
  details.delete(key(cwd, n));
}

// Only the newest commit, for a page that is open. What was kept is dropped when it has an older one.
export async function headOf(cwd: string, n: number) {
  const sha = (await api(cwd, [`repos/{owner}/{repo}/pulls/${n}`, '--jq', '.head.sha'])).trim();
  const kept = await details.get(key(cwd, n))?.detail.catch(() => null);
  if (kept && kept.sha !== sha) details.delete(key(cwd, n));
  return { sha };
}

type Author = { login?: string; name?: string } | null;
type ViewedThread = {
  id: string;
  path: string;
  line: number | null;
  diffSide: PullSide;
  isResolved: boolean;
  isOutdated: boolean;
  comments: {
    nodes: {
      databaseId: number;
      author: Author;
      body: string;
      createdAt: string;
      state: string;
      viewerDidAuthor: boolean;
    }[];
  };
};

const THREADS = `query($owner: String!, $name: String!, $number: Int!, $endCursor: String) {
  repository(owner: $owner, name: $name) { pullRequest(number: $number) {
    reviewThreads(first: 50, after: $endCursor) {
      nodes { id path line diffSide isResolved isOutdated
        comments(first: 100) { nodes { databaseId author { login } body createdAt state viewerDidAuthor } } }
      pageInfo { hasNextPage endCursor }
    }
  } }
}`;

export async function threadsOf(cwd: string, n: number | string): Promise<PullThread[]> {
  const out = await api(cwd, [
    ...['graphql', '--paginate', '-f', `query=${THREADS}`],
    ...['-F', 'owner={owner}', '-F', 'name={repo}', '-F', `number=${n}`],
    ...['--jq', '.data.repository.pullRequest.reviewThreads.nodes[]'],
  ]);
  return out
    .split('\n')
    .filter(Boolean)
    .map((l) => JSON.parse(l) as ViewedThread)
    .flatMap((t) => {
      // A comment of a review that is not sent is only for whoever writes it.
      const comments = t.comments.nodes.filter((c) => c.state !== 'PENDING');
      if (!comments.length) return [];
      return [
        {
          id: t.id,
          path: t.path,
          line: t.line ?? 0,
          side: t.diffSide,
          solved: t.isResolved,
          outdated: t.isOutdated,
          first: comments[0].databaseId,
          comments: comments.map((c) => ({
            author: c.author?.login ?? '',
            // What was written on the web has the line ends of Windows.
            text: c.body.replaceAll('\r\n', '\n'),
            at: c.createdAt,
            ...(c.viewerDidAuthor && { mine: true as const }),
          })),
        },
      ];
    });
}

const tooLarge = (err: unknown) => /HTTP 406|diff exceeded the maximum/i.test((err as Error).message);

// GitHub gives nothing for more than 20,000 lines or 300 files, so git reads those.
async function gitDiff(cwd: string, n: string, base: string, head: string) {
  const [to, from] = [`refs/mekk/pull/${n}`, `refs/mekk/pull/${n}-base`];
  await safeGit(cwd, ['fetch', '-q', 'origin', `+refs/pull/${n}/head:${to}`, `+refs/heads/${base}:${from}`]);
  const since = (await safeGit(cwd, ['merge-base', from, head])).trim();
  return safeGit(cwd, ['-c', 'core.quotePath=false', 'diff', '--no-ext-diff', '--no-textconv', since, head]);
}

const ghDiff = (cwd: string, n: string) =>
  gh(cwd, 'pr', 'diff', n).catch((err) => {
    if (tooLarge(err)) return null;
    throw err;
  });

// The patch as far as it is shown, and each file with what changes in it.
export function withPatch(diff: string, viewed: PullFile[] | null) {
  const patches = splitPatch(diff);
  const { diff: shown, parts } = cutPatch(patches);
  const texts = new Map(patches.map((p) => [p.path, p.text]));
  const files = (viewed ?? filesOf(patches)).map((f) => ({
    ...f,
    hash: hashOf(texts.get(f.path) ?? f.path),
    ...parts.get(f.path),
  }));
  return { diff: shown, files };
}

const VIEW =
  'title,author,url,state,baseRefName,headRefOid,body,reviews,comments,files,commits,statusCheckRollup,headRefName,isDraft,mergeable,reviewRequests,autoMergeRequest,createdAt';

type Viewed = {
  title: string;
  author: Author;
  url: string;
  state: PullRequestDetail['state'];
  baseRefName: string;
  headRefOid: string;
  body: string;
  reviews: { author: Author; state: string; body: string; submittedAt: string }[];
  comments: { author: Author; body: string; createdAt: string }[];
  files: PullFile[];
  commits: { oid: string; messageHeadline: string; committedDate?: string; authors: NonNullable<Author>[] }[];
  statusCheckRollup: Check[];
  headRefName?: string;
  isDraft?: boolean;
  mergeable?: string;
  // A person has a login, a team a name.
  reviewRequests?: { login?: string; name?: string; slug?: string }[];
  autoMergeRequest?: object | null;
  createdAt?: string;
};

const reviewsOf = (d: Viewed) =>
  [
    ...d.reviews
      .filter((r) => r.state !== 'PENDING' && (r.body || r.state !== 'COMMENTED'))
      .map((r) => ({ author: r.author?.login ?? '', state: r.state, body: r.body, at: r.submittedAt })),
    ...d.comments.map((c) => ({
      author: c.author?.login ?? '',
      state: 'COMMENTED',
      body: c.body,
      at: c.createdAt,
    })),
  ].sort((a, b) => a.at.localeCompare(b.at));

// known: the newest commit as the list had it.
async function prDetail(cwd: string, n: string, known?: string): Promise<PullRequestDetail> {
  const [view, early, threads, events, me] = await Promise.all([
    gh(cwd, 'pr', 'view', n, '--json', VIEW),
    ghDiff(cwd, n),
    threadsOf(cwd, n),
    eventsOf(cwd, n),
    viewerName(cwd),
  ]);
  const d = JSON.parse(view) as Viewed;
  // A commit may have come between the two answers, and the page must not name one that its diff does not have.
  const given = early === null || d.headRefOid === known ? early : await ghDiff(cwd, n);
  const base = d.baseRefName || (await defaultBranch(cwd));
  const diff = given ?? (await gitDiff(cwd, n, base, d.headRefOid));
  const viewed = given === null || d.files.length >= MAX_VIEWED ? null : d.files;
  const author = d.author?.login ?? '';
  const reviews = reviewsOf(d);
  const asked = (d.reviewRequests ?? []).map((r) => r.login || r.name || r.slug || '').filter(Boolean);
  const opened = { author, at: d.createdAt ?? '', commits: d.commits.length };
  return {
    branch: d.headRefName ?? '',
    draft: d.isDraft ?? false,
    conflicts: d.mergeable === 'CONFLICTING',
    auto: !!d.autoMergeRequest,
    people: peopleOf(reviews, asked, author, me),
    moments: momentsOf(opened, reviews, events, base, me),
    sha: d.headRefOid ?? '',
    title: d.title,
    author,
    url: d.url,
    base,
    state: d.state,
    body: d.body,
    checks: d.statusCheckRollup.map((c) => ({
      name: c.name || c.context || '',
      state: checkState(c),
      url: c.detailsUrl || c.targetUrl || '',
    })),
    reviews,
    commits: d.commits.map((c) => ({
      oid: c.oid,
      message: c.messageHeadline,
      author: c.authors[0]?.login || c.authors[0]?.name || '',
      at: c.committedDate ?? '',
    })),
    threads,
    ...withPatch(diff, viewed?.map(({ path, additions, deletions }) => ({ path, additions, deletions })) ?? null),
  };
}
