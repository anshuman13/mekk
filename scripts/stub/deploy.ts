// The stub's deploys: production is three changes behind main, staging has main and test runs a branch. A deploy that is
// started moves one step at a time and ends. POST /stub/deploy sets another start.
import type { DeployChange, DeployEnv, DeployRecord, DeployStatus, DeployVersion } from '../../shared/protocol';
import { summarize } from '../../server/src/integrations/deploy/deploy';
import { goingTitle, liveOf, questionOf } from '../../server/src/integrations/deploy/page';
import { checksOf } from '../../server/src/integrations/deploy/version';

const HOUR = 3_600_000;
const DAY = 24 * HOUR;
const STEP_MS = 6000;
const STEPS = ['Database', 'App', 'Smoke tests'];
const full = (hash: string) => hash.padEnd(40, '0');
const [MAIN, MOVED, OLD, OLDER] = ['abc1234', 'fed9876', 'b2b2b2b', 'a0a0a0a'].map(full);
export const DEPLOY_STATES = [
  'out',
  'going',
  'failed',
  'checks-failed',
  'checks-running',
  'no-checks',
  'moved',
  'offline',
  'taken',
  'many-failed',
  'no-reason',
  'broken-file',
  'no-file',
  'none',
];

type Going = { env: string; sha: string; branch: string; at: number; still: boolean };
let state = 'start';
let going: Going | null = null;
let records: Record<string, DeployRecord[]> = {};
let nextId = 40;
let moved = false;
const boot = Date.now();
const iso = (ago: number) => new Date(Date.now() - ago).toISOString();

const record = (
  sha: string,
  branch: string,
  ago: number,
  by: string,
  more: Partial<DeployRecord> = {},
): DeployRecord => {
  const id = nextId++;
  return {
    id,
    sha,
    ref: '',
    branch,
    state: 'success',
    description: 'type:deploy',
    at: iso(ago),
    changed: iso(ago - 60_000),
    by,
    mine: false,
    url: `https://deploy.example.com/shop/${id}`,
    ...more,
  };
};
const was = { state: 'inactive' };

function start(to: string) {
  [state, going, moved] = [to, null, false];
  const prod = [record(OLD, 'main', 11 * DAY, 'Grace'), record(OLDER, 'main', 13 * DAY, 'Grace', was)];
  records = {
    'shop/prod': prod,
    'shop/staging': [record(MAIN, 'main', 2 * HOUR, 'Ada'), record(OLD, 'main', 12 * DAY, 'Ada', was)],
    'shop/test': [record(full('5a5a5a5'), 'open-saturdays', DAY, 'Ada', { mine: true })],
  };
  if (to === 'out') prod.unshift(record(MAIN, 'main', 5 * 60_000, 'Ada', { mine: true }));
  if (to === 'out') Object.assign(prod[1], was);
  if (to === 'failed') prod.unshift(record(MAIN, 'main', 4 * 60_000, 'Ada', { state: 'failure', mine: true }));
  if (to === 'no-reason') prod.unshift(record(MAIN, 'main', 4 * 60_000, 'Ada', { state: 'failure', mine: true }));
  if (to === 'many-failed')
    prod.unshift(
      ...Array.from({ length: 12 }, (_, i) => record(MAIN, 'main', (i + 1) * HOUR, 'Ada', { state: 'failure' })),
    );
  if (to === 'taken') {
    prod.unshift(record(OLD, 'main', 20 * 60_000, 'Ada', { mine: true }), record(MAIN, 'main', HOUR, 'Ada', was));
    Object.assign(prod[2], was);
  }
  if (to === 'none') records['shop/test'] = [];
  if (to === 'going') going = { env: 'shop/prod', sha: MAIN, branch: 'main', at: Date.now() - STEP_MS, still: true };
}
start('start');

export function setDeploy(to: string) {
  if (to !== 'start' && !DEPLOY_STATES.includes(to)) return false;
  start(to);
  return true;
}

const main = () => (moved ? MOVED : MAIN);
const change = (title: string, by: string, ago: number) => ({ title, by, at: iso(ago) });

// What main has and a deployed commit has not, newest first.
function changesSince(sha: string): DeployChange[] {
  if (sha === main()) return [];
  const later = moved ? [change('Print a label for a repair', 'Lin', 20_000)] : [];
  if (sha === MAIN) return later;
  return [
    ...later,
    change('Open the shop on Saturdays', 'Ada', 3 * 60_000),
    change('Load photos faster', 'Alan', DAY),
    change('Fix the price of a tube', 'Grace', 4 * DAY),
  ];
}

const newsOf = (from: string | undefined, to: string) =>
  from && from !== to && to === main()
    ? { count: changesSince(from).length, lost: 0, changes: changesSince(from) }
    : null;

const check = (name: string, conclusion: string) => ({ name, conclusion });
const rollup = (bad: string) => {
  const [first, second] = ['Tests', 'Types'].map((n) => check(n, bad));
  const rest = ['Lint', 'Build', 'Links'].map((n) => check(n, 'SUCCESS'));
  const word = bad === 'SUCCESS' ? bad : bad ? 'FAILURE' : 'PENDING';
  return { state: word, contexts: { totalCount: 5, nodes: [first, second, ...rest] } };
};
const checks = () => {
  if (state === 'no-checks') return checksOf(null);
  return checksOf(rollup(state === 'checks-failed' ? 'FAILURE' : state === 'checks-running' ? '' : 'SUCCESS'));
};

// Writes down the end of the one that runs, once its steps are over.
function settle() {
  if (!going || going.still || Date.now() - going.at < STEPS.length * STEP_MS) return;
  const list = records[going.env];
  for (const d of list) if (d.state === 'success') d.state = 'inactive';
  const took = Date.now() - going.at;
  list.unshift(
    record(going.sha, going.branch, took, 'Ada', { mine: true, changed: iso(took - STEPS.length * STEP_MS) }),
  );
  going = null;
}

function runningIn(e: DeployEnv): DeployEnv['running'] {
  if (going?.env !== e.name) return null;
  const { sha, branch, at, still } = going;
  const now = still ? 1 : Math.floor((Date.now() - at) / STEP_MS);
  const [by, mine] = ['Ada', true];
  const title = goingTitle({ ...record(sha, branch, 0, by), id: 0 }, 'main', e.words, newsOf(e.deployed?.sha, sha));
  const stepState = (i: number) => (i < now ? 'done' : i === now ? 'running' : 'todo');
  const steps = STEPS.map((name, i) => ({ name, state: stepState(i) as 'done' | 'running' | 'todo' }));
  return { title, at: new Date(at).toISOString(), by, mine, steps };
}

const newsAt = (changes: DeployChange[]) => ({ count: changes.length, changes });
const OLDEST = [change('Sort the tubes by size', 'Alan', 12 * DAY)];

function failedAt(d: DeployRecord): DeployEnv['failed'] {
  const no = { at: d.changed, step: '', why: '', url: d.url, silent: false, lines: [] };
  if (state === 'no-reason') return no;
  const said = ['Database done', 'App done', 'Smoke tests started', 'Smoke tests failed: DATABASE_URL is not set'];
  return { ...no, step: 'Smoke tests', why: '', lines: said.map((text) => ({ at: d.changed, text })) };
}

const BROKEN = {
  line: 9,
  says: 'Line 9 of the deploy file has a place without a name. What runs now goes on.',
  file: '/repo/.deploy/app.yaml',
  near: '7    - name: shop/prod\n8      default_branch_only: true\n9    - name:',
  ask: 'Line 9 of /repo/.deploy/app.yaml has a place without a name, so Mekk lets nothing out. Repair the file.',
};

function envOf(name: string): DeployEnv {
  const all = Object.keys(records).map((n) => n.replace('shop/', ''));
  const production = name === 'shop/prod';
  const kind = { production, defaultBranchOnly: name === 'shop/staging' };
  const e = summarize(name, 'shop', kind, records[name] ?? [], all);
  const changes = e.deployed ? changesSince(e.deployed.sha) : [];
  const { latest: d } = e;
  return {
    ...e,
    behind: e.deployed && changes.length,
    changes,
    address: name === 'shop/test' && e.deployed ? 'https://test.shop.example.com' : '',
    running: runningIn(e),
    leaves: production && e.rollbackTo ? newsAt(e.deployed?.sha === MAIN ? changesSince(OLD) : OLDEST) : null,
    taken: e.taken && { ...e.taken, ...newsAt(changesSince(OLD)) },
    failed: d?.state === 'failure' ? failedAt(d) : null,
  };
}

function status(): DeployStatus {
  const envs = Object.keys(records).map(envOf);
  const head = { sha: main(), branch: 'main' };
  const page: DeployStatus = {
    apps: ['shop'],
    app: 'shop',
    repo: 'o/r',
    serviceUrl: 'https://deploy.example.com/shop',
    head,
    envs,
    live: liveOf(envs, head, checks()),
  };
  if (state === 'broken-file') return { ...page, live: null, broken: BROKEN };
  if (state !== 'offline' || !page.live) return page;
  const live = { ...page.live, checks: { state: 'none' as const, text: '', failed: [] }, act: null, button: '' };
  return { ...page, live, asOf: new Date(boot).toISOString() };
}

const refusal = (error: string) => ({ body: { error }, status: 500 });
const fine = (body: unknown) => ({ body, status: 200 });
const BRANCHES = [
  { name: 'online-booking', ago: 2 * HOUR },
  { name: 'gift-cards', ago: 3 * HOUR },
  { name: 'repair-labels', ago: 4 * DAY },
  { name: 'main', ago: 3 * 60_000 },
];
const shaOf = (ref: string) => (ref === 'main' ? main() : full(Buffer.from(ref).toString('hex').slice(0, 7)));

function branches(q: string) {
  const found = BRANCHES.filter((b) => b.name.includes(q));
  return { branches: found.map((b) => ({ ref: b.name, title: b.name, at: iso(b.ago) })) };
}

// Why it may not go there now. In the state "moved", main gets one more change when a deploy is asked for.
function refused(e: DeployEnv | null, ref: string, seen: string) {
  if (!e) return refusal('Unknown environment');
  if (e.running) return refusal(`Nothing was sent. Another deploy to ${e.words} is on its way.`);
  if (e.production && ref !== 'main') return refusal('Nothing was sent. Only main goes to production.');
  if (!BRANCHES.some((b) => b.name === ref)) return refusal(`GitHub has no branch or commit called ${ref}.`);
  if (state === 'moved') moved = true;
  return ref === 'main' && seen && seen !== main() ? refusal('Nothing was sent. A new change came in.') : null;
}

function version(name: string, ref: string, seen: string) {
  const e = records[name] ? envOf(name) : null;
  const no = refused(e, ref, seen);
  if (no || !e) return no;
  const [isMain, sha, went] = [ref === 'main', shaOf(ref), checks()];
  const now = e.deployed && { branch: e.deployed.branch };
  const [same, to, news] = [e.deployed?.sha === sha, e.words, isMain ? newsOf(e.deployed?.sha, sha) : null];
  const words = questionOf({
    what: ref,
    isMain,
    main: 'main',
    to,
    production: e.production,
    same,
    now,
    news,
    checks: went,
    taken: e.taken && { count: e.taken.count, whole: e.taken.sha === sha },
  });
  return fine({ ref, sha, ...words, checks: went.state } satisfies DeployVersion);
}

function go(env: string, sha: string, branch: string) {
  going = { env, sha, branch, at: Date.now(), still: false };
  return fine({ ok: true });
}

function run(body: string) {
  const { env = '', ref = '', sha = '' } = JSON.parse(body || '{}') as { env?: string; ref?: string; sha?: string };
  if (!sha) return refusal('Nothing was sent. Update Mekk to see what goes there first.');
  return refused(records[env] ? envOf(env) : null, ref, sha) ?? go(env, sha, ref);
}

function rollback(body: string) {
  const { env = '' } = JSON.parse(body || '{}') as { env?: string };
  const to = records[env] && envOf(env).rollbackTo;
  return to ? go(env, to.sha, to.branch) : refusal('No earlier successful deploy to roll back to');
}

const FIX =
  '2 checks failed on main: Tests, Types. This folder has its newest commit, on a branch of its own.\n\nFix what failed and run the checks. Do not push or deploy.';

function read(route: string, asked: URLSearchParams) {
  if (route === 'status')
    return state === 'no-file' ? refusal('shop has no deploy app (no .deploy/app.yaml)') : fine(status());
  if (route === 'version') return version(asked.get('env') ?? '', asked.get('ref') || 'main', asked.get('seen') ?? '');
  return route === 'branches' ? fine(branches(asked.get('q') ?? '')) : null;
}

// Answers as the server does: only main goes to production, and only as the question showed it.
export function deployAct(method: string, u: URL, body: string) {
  if (!u.pathname.startsWith('/api/deploy/')) return null;
  settle();
  const route = u.pathname.slice('/api/deploy/'.length);
  if (method !== 'POST') return read(route, u.searchParams);
  if (route === 'run') return run(body);
  if (route === 'rollback') return rollback(body);
  return route === 'fix' ? fine({ cwd: '/repo-main', text: FIX }) : null;
}
