import { readFile, readdir } from 'node:fs/promises';
import path from 'node:path';
import { NotFound, parseObject } from '../../../../shared/node/http.js';
import type { DeployEnv, DeployNews, DeployRecord, DeployStatus } from '../../../../shared/protocol.js';
import { inside } from '../../../../shared/util.js';
import { deployUrl } from '../../settings.js';
import { workspaceDirs } from '../../workspace/files.js';
import { execText } from '../../execText.js';
import { branches } from './branches.js';
import { type AppFile, BadFile, guarded, labelOf, parseApp } from './file.js';
import { fixMain } from './fix.js';
import { follow, newestFollowed } from './follow.js';
import { api, GitHubAway, graphql } from './gh.js';
import { goingTitle, inWords, liveOf, placeName, toldOf } from './page.js';
import { failedSteps, isCanceled, isFailed, isGoing, isSilent, reasonOf, runningSteps } from './steps.js';
import { allowed, checksOf, compare, find, readVersion } from './version.js';

// A version that was taken back is only known by the deploys around it, so more are read than the apps get.
const [READ, SHOWN] = [50, 10];
const MOST_KEPT = 50;

type App = AppFile & { dir: string };
type Node = {
  databaseId: number;
  commitOid: string;
  ref: { name: string } | null;
  description: string | null;
  payload: string | null;
  createdAt: string;
  creator: { login: string; name?: string | null } | null;
  latestStatus: {
    state: string;
    description: string | null;
    logUrl: string | null;
    environmentUrl: string | null;
    createdAt: string;
  } | null;
};

const git = async (args: string[], cwd: string) => (await execText('git', args, { cwd, timeout: 20_000 })).trim();

const subdirs = async (dir: string) =>
  (await readdir(dir, { withFileTypes: true }).catch(() => []))
    .filter((d) => d.isDirectory() && !d.name.startsWith('.') && d.name !== 'node_modules')
    .map((d) => path.join(dir, d.name));

function read(file: string, text: string) {
  try {
    return parseApp(text);
  } catch (err) {
    if (err instanceof BadFile) err.file = file;
    throw err;
  }
}

async function findApps(root: string) {
  const level1 = await subdirs(root);
  const level2 = (await Promise.all(level1.map(subdirs))).flat();
  const apps = await Promise.all(
    [root, ...level1, ...level2].map(async (dir) => {
      for (const f of ['app.yaml', 'app.yml']) {
        const file = path.join(dir, '.deploy', f);
        const text = await readFile(file, 'utf8').catch(() => '');
        if (text.trim()) return { ...read(file, text), dir };
      }
      return null;
    }),
  );
  return apps.filter((a): a is App => a !== null);
}

// A folder with nothing to deploy, which the background poll skips quietly.
class NoApp extends Error {}

type Context = { cwd: string; apps: App[]; app: App; repo: string };

async function context(cwd: string, want: string | null): Promise<Context> {
  const root = await git(['rev-parse', '--show-toplevel'], cwd).catch(() => {
    throw new NoApp('This chat is not in a git repo');
  });
  const apps = await findApps(root);
  if (!apps.length) throw new NoApp(`${path.basename(root)} has no deploy app (no .deploy/app.yaml)`);
  const score = (a: App) => (inside(cwd, a.dir) ? a.dir.length : 0);
  apps.sort((a, b) => score(b) - score(a));
  const app = apps.find((a) => a.project === want) ?? apps[0];
  if (!app.envs.length) throw new Error(`${app.project} lists no environments in .deploy/app.yaml`);
  const remote = await git(['remote', 'get-url', 'origin'], root).catch(() => '');
  const repo = remote.match(/github\.com[:/]([^/]+\/[^/]+?)(\.git)?$/)?.[1];
  if (!repo) throw new Error('The repo has no GitHub origin remote, which the deploy service deploys from');
  return { cwd, apps, app, repo };
}

// Whether what is on the main branch can go to customers from Going live. Reads only files of this Mac.
export async function goesLive(cwd: string) {
  if (!deployUrl()) return false;
  const found = await context(cwd, null).catch(() => undefined);
  return !!found?.apps.some((a) => guarded(a).size > 0);
}

const deploymentUrl = (repo: string, project: string, id: number) =>
  `${deployUrl()}/repo/${repo.split('/')[1]}/project/${project}/deployments/${id}`;

// The deploy service keeps the branch in its payload, which is JSON and sometimes JSON inside a string.
function payloadBranch(payload: string | null): string {
  try {
    let at: unknown = payload;
    for (let i = 0; i < 2 && typeof at === 'string'; i++) at = JSON.parse(at);
    const { branch } = (at ?? {}) as { branch?: unknown };
    return typeof branch === 'string' ? branch : '';
  } catch {
    return '';
  }
}

const record = (n: Node, repo: string, project: string, me: string): DeployRecord => ({
  id: n.databaseId,
  sha: n.commitOid,
  ref: n.ref?.name ?? '',
  branch: n.description || payloadBranch(n.payload) || n.ref?.name || '',
  state: (n.latestStatus?.state ?? 'pending').toLowerCase(),
  description: n.latestStatus?.description ?? '',
  at: n.createdAt,
  changed: n.latestStatus?.createdAt ?? n.createdAt,
  by: n.creator?.name || n.creator?.login || '',
  mine: !!me && n.creator?.login === me,
  url: n.latestStatus?.logUrl || deploymentUrl(repo, project, n.databaseId),
});

// The version to put back, and the later ones that were taken back once, by when they went out. `ran` is what succeeded,
// newest first, from the version that runs now. Going back to a version takes back all that went out after it.
function earlier(ran: DeployRecord[]) {
  const line: DeployRecord[] = [];
  const taken = new Map<string, DeployRecord>();
  for (const d of [...ran].reverse()) {
    const at = line.findIndex((v) => v.sha === d.sha);
    taken.delete(d.sha);
    if (at < 0) line.push(d);
    else for (const v of line.splice(at + 1)) taken.set(v.sha, v);
  }
  const to = line.at(-2) ?? null;
  const skipped = to ? [...taken.values()].filter((v) => ran.indexOf(v) < ran.indexOf(to)) : [];
  return { rollbackTo: to, skipped: skipped.map((v) => v.at) };
}

// The deploy that was taken away when the version that runs now was put back, and when that was.
function takenBack(ran: DeployRecord[]): DeployEnv['taken'] {
  const now = ran[0];
  const i = ran.findIndex((d) => d.sha !== now?.sha);
  if (i < 0 || !ran.slice(i).some((d) => d.sha === now.sha)) return null;
  const { at, by, mine } = ran[i - 1];
  return { sha: ran[i].sha, at, by, mine, count: 0, changes: [] };
}

export function summarize(
  name: string,
  project: string,
  { defaultBranchOnly = false, production = false }: { defaultBranchOnly?: boolean; production?: boolean },
  history: DeployRecord[],
  labels: string[] = [],
): DeployEnv {
  const i = history.findIndex((d) => d.state === 'success');
  const deployed = history[i] ?? null;
  const ran = deployed ? history.slice(i).filter((d) => ['success', 'inactive'].includes(d.state)) : [];
  const label = labelOf(name, project);
  const place = placeName(label, labels);
  return {
    name,
    label,
    place,
    words: inWords(place),
    production,
    defaultBranchOnly,
    deployed,
    latest: history.find((d) => !isCanceled(d)) ?? null,
    ...earlier(ran),
    failures: history.slice(0, i < 0 ? undefined : i).filter((d) => isFailed(d.state) && !isCanceled(d)).length,
    leaves: null,
    taken: production || defaultBranchOnly ? takenBack(ran) : null,
    history: history.slice(0, SHOWN),
    behind: null,
    changes: [],
    address: '',
    running: null,
    failed: null,
  };
}

const FIELDS = `databaseId commitOid ref { name } description payload createdAt creator { login ... on User { name } }
  latestStatus { state description logUrl environmentUrl createdAt }`;

type Main = { name: string; target: { oid: string } };
type Nodes = { nodes: Node[]; pageInfo: { hasNextPage: boolean; endCursor: string } };

const deploymentsOf = (env: string, after = '') =>
  `deployments(environments: [${JSON.stringify(env)}], first: ${READ}, ${after && `after: ${JSON.stringify(after)}, `}orderBy: { field: CREATED_AT, direction: DESC }) { nodes { ${FIELDS} } pageInfo { hasNextPage endCursor } }`;

const worked = (n: Node) => n.latestStatus?.state.toLowerCase() === 'success';

// Reads on until one worked, and one page more for the versions before it.
export async function untilWorked(first: Nodes, next: (after: string) => Promise<Nodes>) {
  let page = first;
  const nodes = [...page.nodes];
  let more = !nodes.some(worked);
  while (more && page.pageInfo.hasNextPage) {
    more = !nodes.some(worked);
    page = await next(page.pageInfo.endCursor);
    nodes.push(...page.nodes);
  }
  return nodes;
}

async function history(cwd: string, repo: string, envs: string[]) {
  const [owner, name] = repo.split('/');
  const parts = envs.map((e, i) => `e${i}: ${deploymentsOf(e)}`);
  const query = `query($owner: String!, $name: String!) { viewer { login } repository(owner: $owner, name: $name) { defaultBranchRef { name target { oid } } ${parts.join(' ')} } }`;
  type Out = { defaultBranchRef: Main | null } & Record<`e${number}`, Nodes>;
  const out = await graphql<{ viewer?: { login: string }; repository: Out }>(cwd, query, { owner, name });
  const main = out.repository.defaultBranchRef;
  if (!main) throw new Error('GitHub did not say what is on the main branch');
  const next = (e: string) => async (after: string) => {
    const page = `query($owner: String!, $name: String!) { repository(owner: $owner, name: $name) { e: ${deploymentsOf(e, after)} } }`;
    return (await graphql<{ repository: { e: Nodes } }>(cwd, page, { owner, name })).repository.e;
  };
  return {
    main: { sha: main.target.oid, branch: main.name },
    me: out.viewer?.login ?? '',
    nodes: await Promise.all(envs.map((e, i) => untilWorked(out.repository[`e${i}`], next(e)))),
  };
}

// The environments with what GitHub keeps of their deploys, all or the one that is named.
async function readEnvs({ cwd, app, repo }: Context, only?: string) {
  const known = app.envs.filter((e) => only === undefined || e.name === only);
  if (!known.length) throw new Error(`Unknown environment: ${only}`);
  const { main, me, nodes } = await history(
    cwd,
    repo,
    known.map((e) => e.name),
  );
  const labels = app.envs.map((e) => labelOf(e.name, app.project));
  const customers = guarded(app);
  const envs = known.map((e, i) => {
    const records = nodes[i].map((n) => record(n, repo, app.project, me));
    const kind = { defaultBranchOnly: e.defaultBranchOnly, production: customers.has(e.name) };
    const env = summarize(e.name, app.project, kind, records, labels);
    const runs = nodes[i].find((n) => n.databaseId === env.deployed?.id);
    return { ...env, address: runs?.latestStatus?.environmentUrl ?? '' };
  });
  return { main, envs };
}

async function deployStatus(ctx: Context): Promise<DeployStatus> {
  const { main, envs } = await readEnvs(ctx);
  return {
    apps: ctx.apps.map((a) => a.project),
    app: ctx.app.project,
    repo: ctx.repo,
    serviceUrl: `${deployUrl()}/repo/${ctx.repo.split('/')[1]}/project/${ctx.app.project}`,
    head: main,
    envs,
    live: null,
  };
}

export async function detectDeployUrl() {
  const apps = (await Promise.all(workspaceDirs().map((d) => findApps(d).catch(() => [])))).flat();
  for (const app of apps.slice(0, 5)) {
    try {
      const { repo } = await context(app.dir, app.project);
      const [nodes] = (await history(app.dir, repo, [app.envs[0].name])).nodes;
      const base = nodes.map((n) => n.latestStatus?.logUrl?.match(/^(https?:\/\/[^/]+)\/repo\//)?.[1]).find(Boolean);
      if (base) return base;
    } catch {
      // This app's repo may be unreachable or have no deployments: try the next one.
    }
  }
  return '';
}

// How the newest deploy goes, or where it stopped.
async function latestOf(cwd: string, repo: string, e: DeployEnv, main: string): Promise<Partial<DeployEnv>> {
  const d = e.latest;
  if (!d) return {};
  if (isGoing(d)) {
    const [steps, news] = await Promise.all([
      runningSteps(cwd, repo, d.id, e.deployed?.id),
      e.deployed && e.deployed.sha !== d.sha ? compare(cwd, repo, e.deployed.sha, d.sha) : null,
    ]);
    return { running: { title: goingTitle(d, main, e.words, news), at: d.at, by: d.by, mine: d.mine, steps } };
  }
  const silent = isSilent(d);
  if (!silent && !isFailed(d.state)) return {};
  const { step, lines } = silent ? { step: '', lines: [] } : await failedSteps(cwd, repo, d.id);
  return { failed: { at: silent ? d.at : d.changed, step, why: reasonOf(d.description), url: d.url, silent, lines } };
}

// What Put back would take away, and what it took away the last time. Both are what one version has and the other has
// not, so the list in the question is the one that stands there afterwards.
async function backOf(cwd: string, repo: string, e: DeployEnv): Promise<Pick<DeployEnv, 'leaves' | 'taken'>> {
  const { deployed: runs, rollbackTo: to, taken } = e;
  const [leaves, took] = await Promise.all([
    runs && to ? compare(cwd, repo, to.sha, runs.sha) : null,
    runs && taken ? compare(cwd, repo, runs.sha, taken.sha) : null,
  ]);
  const news = (n: DeployNews) => ({ count: n.count, changes: n.changes });
  return { leaves: leaves && news(leaves), taken: taken && { ...taken, ...(took && news(took)) } };
}

// The status with what main has and each environment has not, how its checks went and what is on its way.
async function readPage(ctx: Context): Promise<DeployStatus> {
  const { cwd, repo } = ctx;
  const [status, { main }] = await Promise.all([deployStatus(ctx), find(cwd, repo, '')]);
  const head = { sha: main.commit.oid, branch: main.name };
  const envs = await Promise.all(
    status.envs.map(async (e) => {
      const [news, latest, back] = await Promise.all([
        e.deployed && compare(cwd, repo, e.deployed.sha, head.sha),
        latestOf(cwd, repo, e, head.branch),
        backOf(cwd, repo, e),
      ]);
      return { ...e, ...(news && { behind: news.count, changes: news.changes }), ...latest, ...back };
    }),
  );
  return { ...status, head, envs, live: liveOf(envs, head, checksOf(main.commit.statusCheckRollup)) };
}

const kept = new Map<string, { at: string; status: DeployStatus }>();

const asKept = ({ at, status }: { at: string; status: DeployStatus }): DeployStatus => ({
  ...status,
  live: status.live && { ...status.live, checks: { state: 'none', text: '', failed: [] }, act: null, button: '' },
  asOf: at,
});

const NONE: DeployStatus = {
  apps: [],
  app: '',
  repo: '',
  serviceUrl: '',
  head: { sha: '', branch: '' },
  envs: [],
  live: null,
};

// The places as they were read before the deploy file got a mistake, with nothing to send.
function asBroken(cwd: string, { line, why, text, file }: BadFile): DeployStatus {
  const last = [...kept].reverse().find(([key]) => key.startsWith(`${cwd} `))?.[1].status ?? NONE;
  const [from, lines] = [Math.max(0, line - 3), text.split('\n')];
  const near = lines.slice(from, line).map((l, i) => `${from + i + 1}  ${l}`);
  return {
    ...last,
    live: null,
    broken: {
      line,
      says: `Line ${line} of the deploy file ${why}. What runs now goes on.`,
      file,
      near: near.join('\n'),
      ask: `Line ${line} of ${file} ${why}, so Mekk lets nothing out. Repair the file and keep what it says of each place. Do not deploy.`,
    },
  };
}

// When GitHub does not answer, what it said last, with nothing to send.
async function pageStatus(cwd: string, want: string | null): Promise<DeployStatus> {
  let ctx: Context;
  try {
    ctx = await context(cwd, want);
  } catch (err) {
    if (err instanceof BadFile) return asBroken(cwd, err);
    throw err;
  }
  const key = `${cwd} ${ctx.app.project}`;
  try {
    const status = await readPage(ctx);
    if (kept.size >= MOST_KEPT) kept.clear();
    kept.set(key, { at: new Date().toISOString(), status });
    return status;
  } catch (err) {
    const last = err instanceof GitHubAway && kept.get(key);
    if (!last) throw err;
    return asKept(last);
  }
}

const runsNow = (e: DeployEnv) => e.deployed && { sha: e.deployed.sha, branch: e.deployed.branch };

function refuseWhenGoing(repo: string, e: DeployEnv) {
  // One that GitHub's list does not have yet counts too.
  const unseen = newestFollowed(repo, e.name) > Math.max(0, ...e.history.map((d) => d.id));
  if (unseen || (e.latest && isGoing(e.latest)))
    throw new Error(`Nothing was sent. Another deploy to ${e.words} is on its way.`);
}

async function version(cwd: string, params: URLSearchParams) {
  const ctx = await context(cwd, params.get('app'));
  const env = (await readEnvs(ctx, params.get('env') ?? '')).envs[0];
  refuseWhenGoing(ctx.repo, env);
  const asked = { ref: (params.get('ref') ?? '').trim(), seen: params.get('seen') ?? '' };
  const { taken } = await backOf(cwd, ctx.repo, env);
  return readVersion(cwd, ctx.repo, { ...env, taken }, runsNow(env), asked);
}

// Status for the background inbox: null when the repo has no deploy app, so the poll skips it quietly.
export async function deployWatch(cwd: string) {
  if (!deployUrl()) return null;
  try {
    return await deployStatus(await context(cwd, null));
  } catch (err) {
    // The page says what is wrong with the file.
    if (err instanceof NoApp || err instanceof BadFile) return null;
    throw err;
  }
}

type Chat = { id: string; cwd: string; sessionId: string | null };
type Sent = { sha: string; branch: string; what: string; isMain: boolean; back: boolean };
type Created = { id: number; sha: string };

// The deployment GitHub made of a request whose answer never came.
async function arrived(cwd: string, repo: string, env: DeployEnv, sha: string): Promise<Created | undefined> {
  const before = Math.max(0, ...env.history.map((d) => d.id));
  const asked = `repos/${repo}/deployments?sha=${sha}&environment=${encodeURIComponent(env.name)}&per_page=5`;
  try {
    const found = JSON.parse(await api(cwd, [asked])) as Created[];
    return found.find((d) => d.id > before && d.sha === sha);
  } catch {
    throw new Error('GitHub did not answer, so Mekk does not know if it was sent.');
  }
}

async function create(cwd: string, repo: string, project: string, env: DeployEnv, sent: Sent): Promise<Created> {
  const body = {
    ref: sent.sha,
    environment: env.name,
    description: sent.branch,
    required_contexts: [],
    auto_merge: false,
    payload: { velo_project: project, branch: null },
  };
  try {
    const args = ['-X', 'POST', `repos/${repo}/deployments`, '--input', '-'];
    const created = JSON.parse(await api(cwd, args, JSON.stringify(body)));
    if (!created.id) throw new Error(created.message ?? 'GitHub did not create the deployment');
    return created;
  } catch (err) {
    const found = await arrived(cwd, repo, env, sent.sha);
    if (found) return found;
    throw new Error(`Nothing was sent. ${(err as Error).message}`);
  }
}

async function send(chat: Chat, { repo, app }: Context, env: DeployEnv, sent: Sent) {
  const from = env.deployed?.sha;
  // Only for the words of the notification, so a deploy does not wait for GitHub to say it.
  const news = from && from !== sent.sha ? await compare(chat.cwd, repo, from, sent.sha).catch(() => null) : null;
  const { id } = await create(chat.cwd, repo, app.project, env, sent);
  await follow({
    id,
    repo,
    cwd: chat.cwd,
    chat: chat.id,
    session: chat.sessionId,
    app: app.project,
    env: env.name,
    told: toldOf({ ...sent, news }, env.words, env.production),
    at: Date.now(),
  });
  return { ok: true };
}

const sending = new Set<string>();

// One at a time to a place, so two presses at once cannot both find it free.
async function toPlace(
  chat: Chat,
  body: Record<string, unknown>,
  what: (ctx: Context, env: DeployEnv) => Promise<Sent>,
) {
  const ctx = await context(chat.cwd, String(body.app ?? ''));
  const key = `${ctx.repo} ${String(body.env)}`;
  if (sending.has(key)) throw new Error('Nothing was sent. Another deploy is on its way there.');
  sending.add(key);
  try {
    const env = (await readEnvs(ctx, String(body.env))).envs[0];
    refuseWhenGoing(ctx.repo, env);
    return await send(chat, ctx, env, await what(ctx, env));
  } finally {
    sending.delete(key);
  }
}

const runDeploy = (chat: Chat, body: Record<string, unknown>) =>
  toPlace(chat, body, async ({ repo }, env) => {
    const [ref, sha, checks] = [body.ref, body.sha, body.checks].map((v) => String(v ?? '').trim());
    const { name, title, isMain, pasted } = await allowed(chat.cwd, repo, env, { ref, sha, checks });
    return { sha, branch: pasted ? '' : name, what: pasted ? `"${title}"` : name, isMain, back: false };
  });

const rollback = (chat: Chat, body: Record<string, unknown>) =>
  toPlace(chat, body, async (_, env) => {
    const to = env.rollbackTo;
    if (!env.deployed || !to) throw new Error('No earlier successful deploy to roll back to');
    if (body.sha !== to.sha) throw new Error('The deploy history changed, refresh and try again');
    return { sha: to.sha, branch: to.branch, what: to.branch, isMain: false, back: true };
  });

export async function deployRoute(chat: Chat, method: string, url: URL, body: () => Promise<string>) {
  const route = url.pathname.slice('/api/deploy/'.length);
  const { cwd } = chat;
  if (route === 'status') return pageStatus(cwd, url.searchParams.get('app'));
  if (route === 'version') return version(cwd, url.searchParams);
  if (route === 'branches') {
    const { repo } = await context(cwd, url.searchParams.get('app'));
    return branches(cwd, repo, (url.searchParams.get('q') ?? '').trim());
  }
  if (method !== 'POST') throw new NotFound(`Unknown deploy route: ${route}`);
  const data = parseObject(await body());
  if (route === 'run') return runDeploy(chat, data);
  if (route === 'rollback') return rollback(chat, data);
  if (route === 'fix') return fixMain(cwd, (await context(cwd, String(data.app ?? ''))).repo);
  throw new NotFound(`Unknown deploy route: ${route}`);
}
