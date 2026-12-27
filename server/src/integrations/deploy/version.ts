// What a deploy would send: read from GitHub, never from the chat's folder, and only what the question showed.
import type { DeployChange, DeployChecks, DeployEnv, DeployVersion } from '../../../../shared/protocol.js';
import { type Check, checkState } from '../github.js';
import { api, GitHubAway, graphql } from './gh.js';
import { names, questionOf, titleOf } from './page.js';

type Commit = {
  oid: string;
  messageHeadline: string;
  statusCheckRollup: { state: string; contexts: { totalCount: number; nodes: Check[] } } | null;
};
type Target = { target: Partial<Commit> };
type Found = { main: { name: string; commit: Commit }; typed: Commit | null };
type Place = Pick<DeployEnv, 'words' | 'production' | 'defaultBranchOnly'>;
// `changes` is what the second commit has and the first has not, newest first; `lost` how many it is without.
type Compared = { count: number; lost: number; changes: DeployChange[] };

const MOST_CHANGES = 50;
const MOST_KEPT = 200;
const SHA = /^[0-9a-f]{40}$/;
const QUERY = `query($owner: String!, $name: String!, $ref: String!, $branch: String!) {
  repository(owner: $owner, name: $name) {
    defaultBranchRef { name target { ...V } } branch: ref(qualifiedName: $branch) { target { ...V } } object(expression: $ref) { ...V }
  }
}
fragment V on Commit {
  oid messageHeadline
  statusCheckRollup { state contexts(first: 100) { totalCount nodes {
    ... on CheckRun { name status conclusion detailsUrl } ... on StatusContext { context state targetUrl }
  } } }
}`;

export async function find(cwd: string, repo: string, ref: string): Promise<Found> {
  const [owner, name] = repo.split('/');
  const fields = { owner, name, ref: ref || 'HEAD', branch: `refs/heads/${ref || 'HEAD'}` };
  const { repository: found } = await graphql<{
    repository: {
      defaultBranchRef: (Target & { name: string }) | null;
      branch: Target | null;
      object: Partial<Commit> | null;
    };
  }>(cwd, QUERY, fields);
  const main = found.defaultBranchRef;
  if (!main?.target.oid) throw new Error('GitHub did not say what is on the main branch');
  const typed = found.branch?.target ?? found.object;
  return { main: { name: main.name, commit: main.target as Commit }, typed: typed?.oid ? (typed as Commit) : null };
}

// Two commits never compare differently later, so an answer is kept.
const compared = new Map<string, Compared>();

// Null when GitHub cannot say, as for a commit it does not have.
export async function compare(cwd: string, repo: string, from: string, to: string): Promise<Compared | null> {
  const key = `${repo} ${from} ${to}`;
  const kept = compared.get(key);
  if (kept) return kept;
  const pick =
    '{count: .total_commits, lost: .behind_by, changes: [.commits[] | {title: (.commit.message | split("\\n")[0]), by: (.commit.author.name // .author.login // ""), at: .commit.committer.date}]}';
  try {
    const got = JSON.parse(await api(cwd, [`repos/${repo}/compare/${from}...${to}`, '--jq', pick])) as Compared;
    const found = {
      ...got,
      changes: got.changes
        .reverse()
        .slice(0, MOST_CHANGES)
        .map((c) => ({ ...c, title: titleOf(c.title) })),
    };
    if (compared.size >= MOST_KEPT) compared.clear();
    compared.set(key, found);
    return found;
  } catch (err) {
    if (err instanceof GitHubAway) throw err;
    return null;
  }
}

const failedText = (failed: string[], all: number) =>
  all === 1
    ? `Its check failed: ${failed[0]}`
    : `${failed.length} of ${all} checks failed: ${failed.length > 4 ? names(failed) : failed.join(', ')}`;

function runningText(running: number, all: number) {
  if (!running) return 'Some of its checks still run';
  return all === 1 ? 'Its check still runs' : `${running} of ${all} checks still run`;
}

// GitHub's word decides when it did not list all checks, and only its SUCCESS means passed.
export function checksOf(rollup: Commit['statusCheckRollup']): DeployChecks {
  if (!rollup?.contexts.totalCount) return { state: 'none', text: 'It has no checks', failed: [] };
  const { totalCount: all, nodes } = rollup.contexts;
  const [failed, running] = (['failure', 'pending'] as const).map((s) =>
    nodes.filter((c) => checkState(c) === s).map((c) => c.name || c.context || ''),
  );
  if (rollup.state === 'SUCCESS')
    return { state: 'passed', text: all === 1 ? 'Its check passed' : `All ${all} checks passed`, failed: [] };
  if (failed.length) return { state: 'failed', text: failedText(failed, all), failed };
  const seen = nodes.length === all ? running.length : 0;
  if (seen || ['PENDING', 'EXPECTED'].includes(rollup.state))
    return { state: 'running', text: runningText(seen, all), failed: [] };
  return { state: 'failed', text: 'Not all of its checks passed', failed: [] };
}

const onlyMain = (env: Place) => env.production || env.defaultBranchOnly;
const refused = (env: Place, main: string) => new Error(`Nothing was sent. Only ${main} goes to ${env.words}.`);

type Runs = { sha: string; branch: string } | null;

// The commit `ref` names (main when empty), or why it may not go there.
async function chosen(cwd: string, repo: string, env: Place, ref: string) {
  const { main, typed } = await find(cwd, repo, ref);
  const isMain = !ref || ref === main.name;
  const commit = isMain ? main.commit : typed;
  if (!commit) throw new Error(`GitHub has no branch or commit called ${ref}. Push it first.`);
  if (onlyMain(env) && commit.oid !== main.commit.oid) throw refused(env, main.name);
  return { commit, main: main.name, isMain, name: isMain ? main.name : ref };
}

// What the question says before `ref` (main when empty) goes to an environment where `now` runs. `seen` is the main the
// page showed: when it has moved, the page has to show the new changes first.
export async function readVersion(
  cwd: string,
  repo: string,
  env: Place & Pick<DeployEnv, 'taken'>,
  now: Runs,
  asked: { ref: string; seen: string },
) {
  const { commit, name, main, isMain } = await chosen(cwd, repo, env, asked.ref);
  if (isMain && SHA.test(asked.seen) && asked.seen !== commit.oid)
    throw moved(name, true, await compare(cwd, repo, asked.seen, commit.oid));
  const same = now?.sha === commit.oid;
  const news = now && !same ? await compare(cwd, repo, now.sha, commit.oid) : null;
  const checks = checksOf(commit.statusCheckRollup);
  const version: DeployVersion = {
    ref: name,
    sha: commit.oid,
    ...questionOf({
      what: SHA.test(name) ? `"${titleOf(commit.messageHeadline)}"` : name,
      isMain,
      main,
      to: env.words,
      production: env.production,
      same,
      now,
      news,
      checks,
      taken: env.taken && { count: env.taken.count, whole: env.taken.sha === commit.oid },
    }),
    checks: checks.state,
  };
  return version;
}

// What the question showed: the commit, and how its checks went.
type Shown = { ref: string; sha: string; checks: string };

// The commit that may go out, or a refusal that says why.
export async function allowed(cwd: string, repo: string, env: Place, { ref, sha, checks }: Shown) {
  if (!sha) throw new Error(`Nothing was sent. Update Mekk to see what goes to ${env.words} first.`);
  if (!SHA.test(sha)) throw new Error('Nothing was sent. That is not a commit.');
  const { main, typed } = await find(cwd, repo, ref);
  const isMain = !ref || ref === main.name;
  const now = isMain ? main.commit : typed;
  if (onlyMain(env) && !isMain) throw refused(env, main.name);
  if (!now) throw new Error(`Nothing was sent. GitHub has no branch or commit called ${ref}.`);
  const name = isMain ? main.name : ref;
  if (sha !== now.oid) throw moved(name, isMain, await compare(cwd, repo, sha, now.oid));
  if (checks !== 'failed' && checksOf(now.statusCheckRollup).state === 'failed')
    throw new Error('Nothing was sent. A check failed since you looked.');
  return { sha, name, isMain, title: titleOf(now.messageHeadline), pasted: SHA.test(name) };
}

function moved(name: string, isMain: boolean, more: Compared | null) {
  const n = more && !more.lost ? more.count : 0;
  if (!n) return new Error(`Nothing was sent. ${name} has changed.`);
  const some = n === 1 ? 'a new change' : `${n} new changes`;
  if (!isMain) return new Error(`Nothing was sent. ${name} has ${some}.`);
  return new Error(`Nothing was sent. ${n === 1 ? 'A new change' : some} came in.`);
}
