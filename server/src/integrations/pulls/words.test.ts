import { describe, expect, it } from 'bun:test';
import type { PullRequestDetail } from '../../../../shared/protocol.js';
import { noDraft, type Draft } from './draft.js';
import { type About, reviewOf } from './words.js';

const NOW = new Date(2026, 11, 27, 12).getTime();
const file = (path: string, more = {}) => ({ path, additions: 1, deletions: 0, hash: `h-${path}`, ...more });
const detail = (more: Partial<PullRequestDetail> = {}): PullRequestDetail => ({
  sha: 's2',
  author: 'Alan',
  state: 'OPEN',
  body: '',
  checks: [{ name: 'lint', state: 'success', url: '' }],
  reviews: [],
  files: [file('a.ts'), file('b.ts')],
  commits: ['s1', 's2'].map((oid) => ({ oid, message: '', author: '' })),
  diff: '',
  ...more,
});
const draft = (more: Partial<Draft> = {}): Draft => ({ ...noDraft(), ...more });
const read = (...paths: string[]) => Object.fromEntries(paths.map((p) => [p, `h-${p}`]));
const about = (more: Partial<NonNullable<About['pr']>> = {}, rest: Partial<About> = {}): About => ({
  pr: { mine: false, reviewRequested: true, draft: false, author: 'Alan', ...more },
  found: null,
  running: () => false,
  now: NOW,
  ...rest,
});
const said = (d: PullRequestDetail, k: Draft, a = about()) => {
  const r = reviewOf(d, k, a);
  return [r.line, r.button?.label ?? ''];
};
const approval = { author: 'Grace', state: 'APPROVED', body: '', at: '' };
const against = { ...approval, author: 'Linus', state: 'CHANGES_REQUESTED' };
const failed = [
  { name: 'lint', state: 'failure' as const, url: '' },
  { name: 'e2e', state: 'pending' as const, url: '' },
];
const at = new Date(2026, 11, 27, 9, 41).getTime();

describe('the line and the button', () => {
  const ASKS = 'Alan asks for your review';
  it.each([
    ['not read', detail(), draft(), about(), ASKS, 'Read the changes'],
    ['half read', detail(), draft({ read: read('a.ts') }), about(), ASKS, 'Read on'],
    ['read', detail(), draft({ read: read('a.ts', 'b.ts') }), about(), ASKS, 'Finish the review'],
    ['new commits', detail(), draft({ seen: { sha: 's1', files: {} } }), about(), ASKS, 'Read the new changes'],
    [
      'approved',
      detail(),
      draft({ sent: { event: 'approve', at, sha: 's2' } }),
      about(),
      'You approved this today at 09:41. Alan can merge it.',
      '',
    ],
    [
      'commented',
      detail(),
      draft({ sent: { event: 'comment', at, sha: 's2' } }),
      about(),
      'You commented on this today at 09:41.',
      'Read the changes',
    ],
    [
      'approved before new commits',
      detail(),
      draft({ sent: { event: 'approve', at, sha: 's1' }, seen: { sha: 's1', files: {} } }),
      about(),
      ASKS,
      'Read the new changes',
    ],
    ['not asked', detail(), draft(), about({ reviewRequested: false }), 'By Alan', 'Read the changes'],
    [
      'your own, approved',
      detail({ reviews: [approval] }),
      draft(),
      about({ mine: true }),
      'Grace approved this and all checks passed.'.replace('all checks', 'the check'),
      'Merge',
    ],
    [
      'your own, against',
      detail({ reviews: [approval, against], checks: failed }),
      draft(),
      about({ mine: true }),
      'Linus asks for changes and 1 of 2 checks failed.',
      'Merge',
    ],
    ['your own, new', detail({ checks: [] }), draft(), about({ mine: true }), 'Nobody has reviewed this yet.', 'Merge'],
    ['merged', detail({ state: 'MERGED' }), draft(), about(), 'Merged', ''],
  ] as const)('%s', (_, d, k, a, line, button) => {
    expect(said(d as PullRequestDetail, k, a)).toEqual([line, button]);
  });
});

it('asks before Approve until all is read, and names the file that is too long', () => {
  const question = (d: PullRequestDetail, k: Draft) => reviewOf(d, k, about()).approve;
  expect(question(detail(), draft({ opened: read('a.ts') }))).toEqual({
    title: 'Approve without reading it?',
    text: 'You have opened 1 of the 2 files.',
  });
  const long = detail({ files: [file('a.ts'), file('x/long.json', { lines: 9, shown: 4 })] });
  const all = draft({ read: read('a.ts', 'x/long.json'), opened: read('x/long.json') });
  expect(question(long, all)).toEqual({
    title: 'Approve without reading all of it?',
    text: 'You have read 1 of the 2 files. long.json is too long to show whole.',
  });
  expect(reviewOf(long, all, about()).button?.act).toBe('finish');
  expect(question(detail(), draft({ read: read('a.ts', 'b.ts') }))).toBeNull();
});

it('says what came with new commits', () => {
  const newer = (k: Draft) => reviewOf(detail(), k, about()).newer?.text;
  expect(newer(draft({ seen: { sha: 's1', files: read('a.ts') } }))).toBe(
    'Alan added 1 commit after you read it. 1 file is different.',
  );
  expect(newer(draft({ seen: { sha: 'gone', files: read('a.ts', 'b.ts') } }))).toBe(
    'Alan replaced the commits after you read it. The files are the same.',
  );
});

it('says what the agent does', () => {
  const asked = { at, chat: 'c1', session: null };
  const row = (a: Partial<About>, k = draft({ asked })) => reviewOf(detail(), k, about({}, a)).rows.agent?.text;
  const found = (when: number) => ({
    repo: '',
    target: '1',
    at: when,
    findings: [{ file: 'a.ts', line: 1, summary: 's' }],
  });
  expect(row({}, draft())).toBeUndefined();
  expect(row({ running: () => true })).toBe('Reading');
  expect(row({ found: found(at - 1) })).toBe('No answer');
  expect(row({ found: found(at + 1) })).toBe('1');
});
