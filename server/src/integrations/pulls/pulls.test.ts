import { afterAll, beforeEach, describe, expect, it, vi } from 'bun:test';
import type { PullReview, PullRequestDetail } from '../../../../shared/protocol.js';

const READ = 'a'.repeat(40);
const NEWER = 'b'.repeat(40);
const patch = (above = '') =>
  `diff --git a/src/pay.ts b/src/pay.ts\n--- a/src/pay.ts\n+++ b/src/pay.ts\n@@ -1,2 +1,3 @@\n${above} first\n+take(code)\n last\n`;

const calls: { args: string[]; input: string }[] = [];
let head = READ;
let diff = patch();
let tooLarge = false;
let mine: object[] = [];
let replies: object[] = [];
// Runs when GitHub is asked to do something, and may refuse it.
let onAct: (args: string[]) => void = () => undefined;

const realModule = { ...(await import('../../../../shared/node/exec.js')) };
// Bun keeps a module mock for every later test file, so the real module goes back after this one.
afterAll(() => vi.mock('../../../../shared/node/exec.js', () => realModule));

const thread = () => ({
  id: 'T1',
  path: 'src/pay.ts',
  line: 2,
  diffSide: 'RIGHT',
  isResolved: false,
  isOutdated: false,
  comments: {
    nodes: [
      {
        databaseId: 70,
        author: { login: 'grace' },
        body: 'Why?',
        createdAt: '',
        state: 'SUBMITTED',
        viewerDidAuthor: false,
      },
      ...replies,
    ],
  },
});
let state = 'OPEN';
let based: object[] = [];
const view = () => ({
  title: 'Gift cards',
  author: { login: 'alan' },
  state,
  headRefOid: head,
  baseRefName: 'main',
  headRefName: 'b',
  body: 'b',
  reviews: [],
  comments: [],
  files: [{ path: 'src/pay.ts', additions: 1, deletions: 0 }],
  commits: [READ, ...(head === NEWER ? [NEWER] : [])].map((oid) => ({ oid, messageHeadline: 'c', authors: [] })),
  statusCheckRollup: [{ name: 'lint', conclusion: 'FAILURE' }],
});
const refused = (stderr: string, stdout = '') => Object.assign(new Error(stderr), { code: 1, stderr, stdout });
const pr = {
  number: 1,
  title: 'Gift cards',
  author: { login: 'alan' },
  headRefName: 'b',
  updatedAt: '',
  statusCheckRollup: [],
};

function answer(args: string[]): unknown {
  if (args[0] === 'api') {
    const asked = args.join(' ');
    if (asked.includes('reviewThreads')) return JSON.stringify(thread());
    if (asked.includes('reviews(last')) return mine;
    onAct(args);
    return asked.includes('--jq .head.sha') ? head : {};
  }
  if (args.includes('--base')) return based;
  if (args[1] === 'list') return args.includes('@me') ? [] : [pr];
  if (args[1] === 'view') return view();
  if (args[1] === 'merge') onAct(args);
  if (args[1] !== 'diff') return '';
  if (tooLarge)
    throw refused('could not find pull request diff: HTTP 406: the diff exceeded the maximum number of lines');
  return diff;
}
vi.mock('../../../../shared/node/exec.js', () => ({
  ...realModule,
  exec: async (cmd: string, args: string[], { input = '' } = {}) => {
    if (cmd === 'git') {
      const [what] = args.filter((a) => /^(diff|merge-base|fetch|symbolic-ref)$/.test(a));
      return { stdout: { diff, 'merge-base': 'base\n', 'symbolic-ref': 'origin/main\n' }[what] ?? '', stderr: '' };
    }
    calls.push({ args, input });
    const out = answer(args);
    return { stdout: typeof out === 'string' ? out : JSON.stringify(out), stderr: '' };
  },
}));

const { github } = await import('./route.js');

let cwd = '';
const uses = {
  folder: async (_: string, n: number) => `/own/${n}`,
  goesLive: async () => true,
  chat: { id: 'c1', sessionId: null },
  projects: () => [],
  running: () => false,
  findings: async () => null,
};
const post = (action: string, body: object = {}) =>
  github(cwd, 'POST', new URL(`http://x/api/gh/pr/1/${action}`), async () => JSON.stringify(body), uses);
const write = (action: string, body: object = {}) => post(action, body) as Promise<PullReview>;
const page = () =>
  github(cwd, 'GET', new URL('http://x/api/gh/pr/1'), async () => '', uses) as Promise<PullRequestDetail>;
const sent = (what: string) =>
  calls.filter((c) => c.args.some((a) => a.endsWith(what))).map((c) => JSON.parse(c.input || '{}'));
// You read one commit, and the page shows a newer one.
async function arrived() {
  const { hash } = (await page()).files[0];
  await write('mark', { path: 'src/pay.ts', hash, as: 'read', sha: READ });
  head = NEWER;
  await github(cwd, 'GET', new URL('http://x/api/gh/pr/1/head'), async () => '', uses);
  await page();
}
const COMMENT = {
  id: 'k1',
  path: 'src/pay.ts',
  line: 2,
  side: 'RIGHT',
  quote: 'take(code)',
  text: 'In one step',
  sha: READ,
};

beforeEach(() => {
  calls.length = 0;
  cwd = `/repo-${Math.random()}`;
  head = READ;
  diff = patch();
  tooLarge = false;
  mine = [];
  replies = [];
  onAct = () => undefined;
  state = 'OPEN';
  based = [];
});

describe('what you read', () => {
  it('stays read when a line above moves it, and opens again when its change is another', async () => {
    const hash = (await page()).files[0].hash;
    await write('mark', { path: 'src/pay.ts', hash, as: 'read', sha: READ });
    head = NEWER;
    diff = patch().replace('@@ -1,2 +1,3 @@', '@@ -8,2 +9,3 @@');
    await github(cwd, 'GET', new URL('http://x/api/gh/pr/1/head'), async () => '', uses);
    expect((await page()).review).toMatchObject({ read: ['src/pay.ts'], newer: { files: [] }, button: { act: 'new' } });
    diff = patch().replace('take(code)', 'take(code, used)');
    head = 'c'.repeat(40);
    await github(cwd, 'GET', new URL('http://x/api/gh/pr/1/head'), async () => '', uses);
    expect((await page()).review).toMatchObject({ read: [], newer: { files: ['src/pay.ts'] } });
  });

  it('moves your comment with its line once you go on, and keeps it when the line is gone', async () => {
    await page();
    await write('comment', COMMENT);
    head = NEWER;
    diff = patch(' new\n');
    await github(cwd, 'GET', new URL('http://x/api/gh/pr/1/head'), async () => '', uses);
    expect((await page()).review?.comments).toMatchObject([{ line: 2, note: 'Not sent yet' }]);
    expect((await write('seen', { sha: NEWER })).comments).toMatchObject([{ line: 3, note: 'Not sent yet' }]);
    head = 'c'.repeat(40);
    diff = patch().replace('take(code)', 'other()');
    await github(cwd, 'GET', new URL('http://x/api/gh/pr/1/head'), async () => '', uses);
    await page();
    expect((await write('seen', { sha: head })).comments).toMatchObject([{ gone: true, note: 'The line is gone' }]);
    await write('send', { event: 'comment', sha: head, text: 'Hm' });
    expect(sent('/reviews')[0]).toMatchObject({ body: 'Hm\n\nsrc/pay.ts, line 3\nIn one step', comments: [] });
  });
});

it('tells an open page that you changed your review on another device', async () => {
  const look = () => github(cwd, 'GET', new URL('http://x/api/gh/pr/1/head'), async () => '', uses);
  const before = (await page()).review?.changed;
  expect(await look()).toMatchObject({ changed: before });
  const { changed } = await write('text', { text: 'From the phone', sha: READ });
  expect(changed).toBeGreaterThan(before ?? 0);
  expect(await look()).toMatchObject({ changed });
});

it('reads a change that is too large for GitHub with git', async () => {
  tooLarge = true;
  expect(await page()).toMatchObject({ diff, files: [{ path: 'src/pay.ts', additions: 1 }] });
});

it('reads the diff again when it may be older than the commit it names', async () => {
  await page();
  expect(calls.filter((c) => c.args[1] === 'diff')).toHaveLength(2);
});

describe('send', () => {
  it('sends the review with its comments for the commit you read, and keeps nothing', async () => {
    await page();
    await write('comment', COMMENT);
    const r = await write('send', { event: 'approve', sha: READ, text: 'Good' });
    expect(sent('/reviews')).toEqual([
      {
        commit_id: READ,
        event: 'APPROVE',
        body: 'Good',
        comments: [{ path: 'src/pay.ts', line: 2, side: 'RIGHT', body: 'In one step' }],
      },
    ]);
    expect(r).toMatchObject({ text: '', comments: [], failed: null, sent: { event: 'approve' }, button: null });
  });

  it.each(['approve', 'request_changes', 'comment'])('refuses %s when a commit came after reading', async (event) => {
    await page();
    head = NEWER;
    await expect(write('send', { event, sha: READ, text: 'x' })).rejects.toThrow('there are commits you have not read');
    expect(sent('/reviews')).toEqual([]);
    expect((await page()).review?.text).toBe('x');
  });

  it.each(['approve', 'request_changes', 'comment'])('refuses %s for commits that only just showed', async (event) => {
    await arrived();
    const body = { event, sha: NEWER, text: 'x' };
    await expect(write('send', body)).rejects.toThrow('there are commits you have not read');
    expect(sent('/reviews')).toEqual([]);
    expect((await page()).review).toMatchObject({ text: 'x', newer: { files: [] } });
    await write('seen', { sha: NEWER });
    expect(await write('send', body)).toMatchObject({ sent: { event } });
  });

  it('does not send a review twice when the first try timed out', async () => {
    await page();
    await write('comment', COMMENT);
    onAct = () => {
      throw refused('dial tcp: i/o timeout');
    };
    const body = { event: 'request_changes', sha: READ, text: 'Fix it' };
    const kept = await write('send', body);
    expect(kept).toMatchObject({ text: 'Fix it', failed: { why: 'away', event: 'request_changes' } });
    expect(kept.comments).toHaveLength(1);
    onAct = () => undefined;
    const at = new Date().toISOString();
    mine = [
      { viewerDidAuthor: true, state: 'CHANGES_REQUESTED', body: 'Fix it', submittedAt: at, commit: { oid: READ } },
    ];
    const done = await write('send', body);
    expect(sent('/reviews')).toHaveLength(1);
    expect(done).toMatchObject({ comments: [], failed: null, sent: { event: 'request_changes' } });
  });

  it('sends it again when the first try did not get there', async () => {
    await page();
    onAct = () => {
      throw refused('dial tcp: i/o timeout');
    };
    await write('send', { event: 'approve', sha: READ, text: '' });
    onAct = () => undefined;
    expect(await write('send', { event: 'approve', sha: READ, text: '' })).toMatchObject({ failed: null });
    expect(sent('/reviews')).toHaveLength(2);
  });

  it('keeps a reply that fails while the rest is out, and then sends only that', async () => {
    await page();
    await write('comment', COMMENT);
    await write('comment', { id: 'k2', path: 'src/pay.ts', line: 2, reply: 'T1', text: 'It says so', sha: READ });
    onAct = (args) => {
      if (args.some((a) => a.endsWith('/replies'))) throw refused('HTTP 502');
    };
    const kept = await write('send', { event: 'approve', sha: READ, text: 'Good' });
    expect(kept).toMatchObject({ text: '', comments: [{ id: 'k2' }], failed: { event: 'comment' } });
    onAct = () => undefined;
    const done = await write('send', { event: 'comment', sha: READ, text: '' });
    expect(sent('/reviews')).toHaveLength(1);
    expect(sent('/comments/70/replies')).toEqual([{ body: 'It says so' }, { body: 'It says so' }]);
    expect(done).toMatchObject({ comments: [], failed: null, sent: { event: 'approve' } });
  });

  it('says when a review that was begun on GitHub is in the way', async () => {
    await page();
    onAct = () => {
      const errors = ['User can only have one pending review per pull request'];
      throw refused('gh: Unprocessable Entity (HTTP 422)', JSON.stringify({ errors }));
    };
    expect(await write('send', { event: 'approve', sha: READ, text: '' })).toMatchObject({ failed: { why: 'open' } });
  });
});

describe('merge and the older review', () => {
  it('merges the commit that was read and says where it went', async () => {
    expect<unknown>(await post('merge', { sha: READ })).toEqual({
      ok: true,
      base: 'main',
      live: true,
      removed: false,
      folder: false,
    });
    expect(calls.find((c) => c.args[1] === 'merge')?.args).toEqual([
      'pr',
      'merge',
      '1',
      '--squash',
      '--match-head-commit',
      READ,
    ]);
    await post('review', { event: 'approve', body: 'ok', sha: READ });
    expect(sent('/reviews')).toEqual([{ event: 'APPROVE', commit_id: READ, body: 'ok' }]);
  });

  it('says what stands in the way, and keeps how the project is merged', async () => {
    expect((await page()).review?.merge).toEqual({
      stops: true,
      text: 'The check failed. Nobody approved this. It goes into main, and its branch is removed.',
      way: 'squash',
    });
    expect((await write('way', { method: 'rebase' })).merge?.way).toBe('rebase');
    expect((await page()).review?.merge?.way).toBe('rebase');
  });

  it('removes the branch once it is merged, but not one that others go into', async () => {
    const removals = () => calls.filter((c) => c.args.includes('DELETE')).map((c) => c.args.at(-1));
    onAct = () => {
      state = 'MERGED';
    };
    based = [{ number: 2 }];
    expect<unknown>(await post('merge', { sha: READ })).toMatchObject({ removed: false });
    expect(removals()).toEqual([]);
    based = [];
    expect<unknown>(await post('merge', { sha: READ })).toMatchObject({ removed: true });
    expect(removals()).toEqual(['repos/{owner}/{repo}/git/refs/heads/b']);
  });

  it('refuses to merge commits that only just showed', async () => {
    await arrived();
    await expect(post('merge', { sha: NEWER })).rejects.toThrow('there are commits you have not read');
    expect(calls.some((c) => c.args[1] === 'merge')).toBe(false);
    await write('seen', { sha: NEWER });
    expect<unknown>(await post('merge', { sha: NEWER })).toMatchObject({ ok: true });
  });

  it('refuses when a commit came after reading, also while GitHub is asked', async () => {
    onAct = () => {
      head = NEWER;
      throw new Error('Head branch was modified');
    };
    await expect(post('merge', { sha: READ })).rejects.toThrow(
      'Nothing was merged: there are commits you have not read',
    );
    await expect(post('review', { event: 'approve', sha: READ })).rejects.toThrow('Nothing was approved');
    await expect(post('merge', {})).rejects.toThrow('Update the app');
    expect(sent('/reviews')).toEqual([]);
  });
});

describe('Merge when ready', () => {
  const asked = () => calls.filter((c) => c.args.some((a) => a.includes('enablePullRequestAutoMerge')));
  const merges = () => calls.filter((c) => c.args[1] === 'merge');

  it('asks GitHub to wait for the commit that was read, and merges nothing itself', async () => {
    await page();
    await post('auto', { on: true, sha: READ, method: 'rebase' });
    expect(asked()).toHaveLength(1);
    expect(asked()[0].args).toEqual(expect.arrayContaining([`sha=${READ}`, 'way=REBASE']));
    expect(merges()).toEqual([]);
  });

  it('refuses when a commit came after reading', async () => {
    await arrived();
    await expect(post('auto', { on: true, sha: NEWER })).rejects.toThrow('commits you have not read');
    await expect(post('auto', { on: true, sha: READ })).rejects.toThrow('commits you have not read');
    expect(asked()).toEqual([]);
  });

  it('says plainly that the project does not allow it', async () => {
    onAct = (args) => {
      if (args.some((a) => a.includes('enablePullRequestAutoMerge')))
        throw refused('gh: Auto merge is not allowed for this repository (enablePullRequestAutoMerge)');
    };
    await expect(post('auto', { on: true, sha: READ })).rejects.toThrow('This project does not allow Merge when ready');
  });
});

it('gives a fix the failed checks and what the reviewers wrote, in a folder of its own', async () => {
  const fix = (await post('fix')) as { cwd: string; text: string };
  expect(fix.cwd).toBe('/own/1');
  expect(fix.text).toContain('The check "lint" failed on pull request #1');
  expect(fix.text).toContain('src/pay.ts:2\ngrace: Why?');
  expect(fix.text).toEndWith('Do not push.');
  await expect(post('checkout', {})).rejects.toThrow('Unknown GitHub route');
});
