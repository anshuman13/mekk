import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterAll, beforeEach, describe, expect, it, vi } from 'bun:test';
import type { DeployStatus, DeployVersion } from '../../../../shared/protocol.js';

const root = mkdtempSync(path.join(os.tmpdir(), 'deploy-'));
mkdirSync(path.join(root, '.deploy'));
writeFileSync(
  path.join(root, '.deploy', 'app.yaml'),
  'project: shop\nenvironments:\n  - name: shop/prod\n  - name: shop/test\n',
);
afterAll(() => rmSync(root, { recursive: true, force: true }));

const sha = (c: string) => c.repeat(40);
const [OLD, MAIN, NEWER, BRANCH] = [sha('a'), sha('b'), sha('c'), sha('d')];
const HOUR = 3_600_000;
const ago = (ms: number) => new Date(Date.now() - ms).toISOString();
const FAILED = { name: 'Types', status: 'COMPLETED', conclusion: 'FAILURE' };
const PASSED = { context: 'lint', state: 'SUCCESS' };

type Status = { state: string; description: string; created_at: string };
type Deploy = { id: number; sha: string; statuses: Status[]; description?: string; payload?: string };
const says = (state: string, description = 'type:deploy', at = 60_000): Status => ({
  state,
  description,
  created_at: ago(at),
});
const step = (name: string, state: string) => says('in_progress', `type:step step:${name} state:${state}`);
// What the last deploy that worked said, newest first.
const WORKED = ['smoke-tests', 'app', 'database'].flatMap((s) => [step(s, 'success'), step(s, 'in_progress')]);

let main = MAIN;
let checks: { state: string; contexts: { totalCount: number; nodes: object[] } } | null = null;
let deploys: Deploy[] = [];
// What was created on the stubbed GitHub.
let sent: { ref: string; environment: string; description: string }[] = [];
// Higher in each test, as GitHub's are.
let nextId = 1000;
// down: nothing answers. slow: a deploy arrives, but its answer does not. lost: it never arrives.
let github: 'up' | 'down' | 'slow' | 'lost' = 'up';
let blind = false;

const setChecks = (state: string, ...nodes: object[]) => {
  checks = { state, contexts: { totalCount: nodes.length, nodes } };
};
const commit = (oid: string) => ({ oid, messageHeadline: `Change ${oid[0]} (#7)`, statusCheckRollup: checks });

const node = (d: Deploy) => ({
  databaseId: d.id,
  commitOid: d.sha,
  ref: null,
  description: d.description ?? null,
  payload: d.payload ?? null,
  createdAt: ago(3 * 60_000),
  creator: { login: 'ada', name: 'Ada' },
  latestStatus: d.statuses[0] && {
    state: d.statuses[0].state.toUpperCase(),
    description: d.statuses[0].description,
    logUrl: '',
    environmentUrl: '',
    createdAt: d.statuses[0].created_at,
  },
});

function graphql(args: string[]) {
  const given = (k: string) => args.find((a) => a.startsWith(`${k}=`))?.slice(k.length + 1) ?? '';
  const defaultBranchRef = { name: 'main', target: commit(main) };
  if (given('query').includes('deployments(')) {
    const nodes = deploys.map(node);
    return { data: { viewer: { login: 'ada' }, repository: { defaultBranchRef, e0: { nodes }, e1: { nodes } } } };
  }
  const branches: Record<string, string> = { main, 'feature/search': BRANCH };
  const branch = branches[given('ref')];
  const known = [OLD, MAIN, NEWER, BRANCH].find((s) => s === given('ref'));
  return {
    data: {
      repository: {
        defaultBranchRef,
        branch: branch ? { target: commit(branch) } : null,
        object: known ? commit(known) : null,
      },
    },
  };
}

function compared(route: string) {
  const [from, to] = route.split('/compare/')[1].split('...');
  const order = [OLD, MAIN, NEWER];
  // The branch left main at its first commit.
  const count = to === BRANCH || from === BRANCH ? 1 : order.indexOf(to) - order.indexOf(from);
  return { count, lost: from === BRANCH ? 1 : 0, changes: [{ title: `Change ${to[0]} (#7)`, by: 'Ada', at: '' }] };
}

function create(input: string) {
  const body = JSON.parse(input);
  if (github === 'lost') throw Object.assign(new Error('x'), { stderr: 'HTTP 502: Bad Gateway' });
  sent.push({ ref: body.ref, environment: body.environment, description: body.description });
  const id = nextId + 100 + sent.length;
  deploys = [{ id, sha: body.ref, statuses: [says('queued')], description: body.description }, ...deploys];
  if (github === 'slow') throw Object.assign(new Error('x'), { killed: true });
  return { id, sha: body.ref };
}

function gh(args: string[], input: string) {
  if (github === 'down') throw Object.assign(new Error('x'), { stderr: 'error connecting to api.github.com' });
  if (args[1] === 'graphql') return graphql(args);
  if (args[1] === '-X') return create(input);
  if (args[1].includes('/compare/')) return compared(args[1]);
  const id = /deployments\/(\d+)\/statuses/.exec(args[1])?.[1];
  if (id) return deploys.find((d) => d.id === Number(id))?.statuses ?? [];
  if (blind) throw Object.assign(new Error('x'), { stderr: 'HTTP 502: Bad Gateway' });
  return deploys.map((d) => ({ id: d.id, sha: d.sha }));
}

const realModule = { ...(await import('../../../../shared/node/exec.js')) };
const realNotify = { ...(await import('../notify.js')) };
// Bun keeps a module mock for every later test file, so the real modules go back after this one.
afterAll(() => {
  vi.mock('../../../../shared/node/exec.js', () => realModule);
  vi.mock('../notify.js', () => realNotify);
});
vi.mock('../../../../shared/node/exec.js', () => ({
  ...realModule,
  exec: async (cmd: string, args: string[], opts: { input?: string }) => {
    const out =
      cmd === 'git' ? (args[0] === 'remote' ? 'git@github.com:o/shop.git' : root) : gh(args, opts.input ?? '');
    return { stdout: typeof out === 'string' ? out : JSON.stringify(out), stderr: '' };
  },
}));
let told: { title: string; body: string; url: string; page?: string }[] = [];
vi.mock('../notify.js', () => ({
  ...realNotify,
  post: (title: string, _: string, body: string, extra: { page?: string }, url: string) =>
    told.push({ title, body, url, page: extra.page }),
}));

const { deployRoute } = await import('./deploy.js');
const { checksOf } = await import('./version.js');
const { isProduction, placeName } = await import('./page.js');
const { followed, startFollowing } = await import('./follow.js');

const chat = { id: 'c1', cwd: root, sessionId: 's1' };
const get = <T = DeployVersion>(route: string) =>
  deployRoute(chat, 'GET', new URL(`http://x/api/deploy/${route}`), async () => '') as Promise<T>;
const status = () => get<DeployStatus>('status');
const post = (route: string, body: object) =>
  deployRoute(chat, 'POST', new URL(`http://x/api/deploy/${route}`), async () =>
    JSON.stringify({ app: 'shop', ...body }),
  );
const run = (env: string, ref: string, seen?: string, shown?: string) =>
  post('run', { env: `shop/${env}`, ref, sha: seen, checks: shown });
const PROD = 'version?app=shop&env=shop/prod';
const FOLLOW_FILE = path.join(os.homedir(), '.mekk/deploys.json');
const until = async (ok: () => boolean) => {
  for (let i = 0; i < 200 && !ok(); i++) await Bun.sleep(5);
};

beforeEach(() => {
  main = MAIN;
  sent = [];
  told = [];
  github = 'up';
  blind = false;
  setChecks('SUCCESS', PASSED, PASSED);
  nextId += 1000;
  deploys = [{ id: nextId, sha: OLD, statuses: [says('success'), ...WORKED] }];
});

describe('a deploy', () => {
  it('sends the main of GitHub that the question showed', async () => {
    const v = await get(PROD);
    expect(v).toMatchObject({ ref: 'main', sha: MAIN, action: 'Deploy', careful: false, checks: 'passed' });
    expect(`${v.question} ${v.detail}`).toBe(
      'Deploy 1 change to production? Customers get it when it is done. All 2 checks passed.',
    );
    await run('prod', v.ref, v.sha, v.checks);
    expect(sent).toEqual([{ ref: MAIN, environment: 'shop/prod', description: 'main' }]);
  });

  it('sends nothing when main moved while the page or the question was open', async () => {
    const v = await get(`${PROD}&seen=${MAIN}`);
    main = NEWER;
    await expect(get(`${PROD}&seen=${MAIN}`)).rejects.toThrow('Nothing was sent. A new change came in.');
    for (const env of ['prod', 'test'])
      await expect(run(env, v.ref, v.sha, v.checks)).rejects.toThrow('Nothing was sent. A new change came in.');
    await expect(run('prod', v.ref, OLD, v.checks)).rejects.toThrow('Nothing was sent. 2 new changes came in.');
    expect(sent).toEqual([]);
  });

  it('takes only main to production', async () => {
    await expect(get(`${PROD}&ref=feature/search`)).rejects.toThrow('Only main goes to production.');
    await expect(run('prod', 'feature/search', BRANCH)).rejects.toThrow('Only main goes to production.');
    expect(sent).toEqual([]);
  });

  it('sends nothing without the commit that was shown, to any place', async () => {
    for (const [env, ref] of [
      ['prod', 'main'],
      ['test', 'feature/search'],
      ['test', BRANCH],
    ])
      await expect(run(env, ref)).rejects.toThrow('Nothing was sent. Update Mekk');
    expect(sent).toEqual([]);
  });

  it('sends a branch to another place as it was shown', async () => {
    const v = await get('version?app=shop&env=shop/test&ref=feature/search');
    expect(v).toMatchObject({ ref: 'feature/search', sha: BRANCH, question: 'Deploy feature/search to Test?' });
    await expect(get('version?app=shop&env=shop/test&ref=nope')).rejects.toThrow('Push it first');
    await expect(run('test', v.ref, MAIN)).rejects.toThrow('Nothing was sent. feature/search has a new change.');
    await run('test', v.ref, v.sha);
    expect(sent).toEqual([{ ref: BRANCH, environment: 'shop/test', description: 'feature/search' }]);
  });

  it('asks with care when checks failed, and sends nothing when one failed after the question', async () => {
    await get(PROD);
    setChecks('FAILURE', FAILED, PASSED);
    await expect(run('prod', 'main', MAIN, 'passed')).rejects.toThrow('A check failed since you looked.');
    expect(sent).toEqual([]);
    const v = await get(PROD);
    expect(v).toMatchObject({ careful: true, action: 'Deploy anyway', question: 'Deploy with 1 failed check?' });
    expect(v.detail).toBe('Types failed. Customers get this change as it is.');
    await run('prod', 'main', MAIN, v.checks);
    expect(sent).toHaveLength(1);
  });

  it('sends nothing while another one is on its way, or twice at once', async () => {
    const both = await Promise.allSettled([1, 2].map(() => run('prod', 'main', MAIN, 'passed')));
    expect(both.map((r) => r.status).sort()).toEqual(['fulfilled', 'rejected']);
    await expect(run('prod', 'main', MAIN, 'passed')).rejects.toThrow('Another deploy to production is on its way.');
    await expect(post('rollback', { env: 'shop/prod', sha: OLD })).rejects.toThrow('is on its way.');
    // GitHub's list does not have it yet.
    deploys = deploys.slice(1);
    await expect(run('prod', 'main', MAIN, 'passed')).rejects.toThrow('is on its way.');
    expect(sent).toHaveLength(1);
  });

  it('finds the one that arrived when GitHub was too slow to say so', async () => {
    github = 'slow';
    expect(await run('prod', 'main', MAIN, 'passed')).toEqual({ ok: true });
    expect(followed(nextId + 101)).toBe(true);
  });

  it('says that nothing was sent only when GitHub says so', async () => {
    github = 'lost';
    await expect(run('prod', 'main', MAIN, 'passed')).rejects.toThrow('Nothing was sent. GitHub does not answer');
    blind = true;
    await expect(run('prod', 'main', MAIN, 'passed')).rejects.toThrow('does not know if it was sent');
  });
});

describe('the page', () => {
  it('says what is not out and what to do about it', async () => {
    const live = async () => (await status()).live;
    expect(await live()).toMatchObject({ title: '1 change is not out', act: 'deploy', button: 'Deploy to production' });
    expect((await status()).envs[0].changes[0].title).toBe('Change b');
    setChecks('FAILURE', FAILED, PASSED);
    expect(await live()).toMatchObject({ act: 'fix', checks: { text: '1 of 2 checks failed: Types' } });
    setChecks('PENDING', { name: 'Types', status: 'IN_PROGRESS' }, PASSED);
    expect(await live()).toMatchObject({ act: null, button: '', checks: { state: 'running' } });
    checks = null;
    expect(await live()).toMatchObject({ act: 'deploy', checks: { text: 'It has no checks' } });
    main = OLD;
    expect(await live()).toMatchObject({ title: 'Everything is out', act: null });
  });

  it('shows the steps of the one that runs, and those still to come', async () => {
    const statuses = [step('app', 'in_progress'), step('database', 'success'), step('database', 'in_progress')];
    const payload = JSON.stringify(JSON.stringify({ branch: 'main' }));
    deploys = [{ id: nextId + 1, sha: MAIN, statuses, payload }, ...deploys];
    const { envs, live } = await status();
    expect(envs[0].running).toMatchObject({
      title: '1 change is going out to production',
      mine: true,
      steps: [
        { name: 'Database', state: 'done' },
        { name: 'App', state: 'running' },
        { name: 'Smoke tests', state: 'todo' },
      ],
    });
    expect(live?.act).toBeNull();
  });

  it('says where one failed, passes over a canceled one, and stops waiting after an hour', async () => {
    const failed = [says('failure'), step('smoke-tests', 'failure'), step('app', 'success')];
    const old = deploys;
    deploys = [{ id: nextId + 1, sha: MAIN, statuses: failed }, ...old];
    const canceled = { id: nextId + 2, sha: MAIN, statuses: [says('failure', 'Canceled: a newer one came')] };
    expect((await status()).envs[0].failed).toMatchObject({ step: 'Smoke tests', why: '', silent: false });
    deploys = [canceled, ...old];
    expect((await status()).envs[0].failed).toBeNull();
    deploys = [{ id: nextId + 3, sha: MAIN, statuses: [says('queued', 'type:deploy', 2 * HOUR)] }, ...old];
    const { envs, live } = await status();
    expect(envs[0]).toMatchObject({ running: null, failed: { silent: true } });
    expect(live?.act).toBe('deploy');
  });

  it('keeps the last state with its time when GitHub does not answer', async () => {
    await status();
    github = 'down';
    const { live, asOf } = await status();
    expect(live).toMatchObject({ title: '1 change is not out', act: null });
    expect(Date.now() - Date.parse(asOf ?? '')).toBeLessThan(5000);
    // Another folder has nothing to show.
    const other = path.join(root, 'other');
    await expect(
      deployRoute({ ...chat, cwd: other }, 'GET', new URL('http://x/api/deploy/status'), async () => ''),
    ).rejects.toThrow('GitHub does not answer');
  });
});

it('tells how a deploy ended once, also after a restart', async () => {
  const saved = (id: number, at = Date.now()) => ({
    id,
    repo: 'o/shop',
    cwd: root,
    chat: 'c1',
    session: 's1',
    app: 'shop',
    env: 'shop/prod',
    told: { out: 'Customers have your change', about: 'Change b', to: 'production', production: true },
    at,
  });
  const [out, failed, silent] = [nextId + 1, nextId + 2, nextId + 3];
  deploys = [
    // A newer one made it inactive after it was out.
    { id: out, sha: MAIN, statuses: [says('inactive'), says('success')] },
    { id: failed, sha: MAIN, statuses: [says('failure'), step('app', 'in_progress')] },
    { id: silent, sha: MAIN, statuses: [says('queued', 'type:deploy', 2 * HOUR)] },
  ];
  writeFileSync(
    FOLLOW_FILE,
    JSON.stringify({ following: [saved(out), saved(failed), saved(silent, Date.now() - 2 * HOUR)], told: [] }),
  );
  const session = (s: string) => (s === 's1' ? 'c9' : undefined);
  await startFollowing(session, 5);
  await until(
    () =>
      told.length === 3 &&
      !JSON.parse(readFileSync(FOLLOW_FILE, 'utf8')).following.some((f: { id: number }) => f.id > nextId),
  );
  expect(told.map((t) => t.title).sort()).toEqual([
    'Customers have your change',
    'No word from the deploy to production',
    'The deploy to production failed',
  ]);
  expect(told.find((t) => t.title.endsWith('failed'))?.body).toStartWith('It stopped at App.');
  expect(told[0]).toMatchObject({ page: 'deploy' });
  expect(told[0].url).toEndWith('/?chat=c9&page=deploy');
  await startFollowing(session, 5);
  await Bun.sleep(30);
  expect(told).toHaveLength(3);
  expect(followed(failed)).toBe(true);
});

it('knows production by its name, and names places plainly', () => {
  expect(['prod', 'prod:no', 'eu-production'].filter((l) => !isProduction(l))).toEqual([]);
  expect(['test', 'preprod', 'pre-prod', 'non_prod:no', 'staging'].filter(isProduction)).toEqual([]);
  expect(placeName('prod:no', ['prod:no', 'test:no'])).toBe('Production');
  expect(placeName('prod:no', ['prod:no', 'prod:fi'])).toBe('Production (no)');
});

it('never says that checks passed when GitHub does not', () => {
  const nodes = [{ name: 'a', conclusion: 'SUCCESS' }];
  const of = (state: string, ...more: object[]) =>
    checksOf({ state, contexts: { totalCount: 130, nodes: [...nodes, ...more] } });
  expect(checksOf(null).state).toBe('none');
  expect(of('SUCCESS')).toMatchObject({ state: 'passed', text: 'All 130 checks passed' });
  expect(of('FAILURE')).toMatchObject({ state: 'failed', text: 'Not all of its checks passed' });
  expect(of('PENDING').state).toBe('running');
  // A failed one wins over those that run.
  expect(of('PENDING', FAILED, { name: 'b', status: 'QUEUED' })).toMatchObject({ state: 'failed', failed: ['Types'] });
});
