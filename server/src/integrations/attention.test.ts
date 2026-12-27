import { afterAll, describe, expect, it, vi } from 'bun:test';
import { promises as realFs } from 'node:fs';
import type { PullRequest } from '../../../shared/protocol.js';

// Bun keeps a module mock for every later test file, so the real module goes back after this one.
const realFsModule = { ...(await import('node:fs/promises')) };
afterAll(() => vi.mock('node:fs/promises', () => realFsModule));
vi.mock('node:fs/promises', () => ({ ...realFs, writeFile: vi.fn(async () => undefined) }));
const { itemsFor, merge, pushKind } = await import('./attention.js');

const pr = (n: number, p: Partial<PullRequest> = {}): PullRequest => ({
  number: n,
  title: `PR ${n}`,
  author: 'me',
  branch: `b${n}`,
  draft: false,
  review: '',
  checks: 'success',
  updatedAt: '',
  url: `https://github.com/o/r/pull/${n}`,
  sha: `sha${n}`,
  additions: 0,
  deletions: 0,
  mine: true,
  reviewRequested: false,
  ...p,
});

describe('itemsFor', () => {
  it('flags my failing, reviewed and approved PRs, review requests and assigned issues', () => {
    const items = itemsFor(
      '/w/r',
      [
        pr(1, { checks: 'failure' }),
        pr(2, { review: 'CHANGES_REQUESTED' }),
        pr(3, { mine: false, reviewRequested: true }),
        pr(4, { review: 'APPROVED' }),
        pr(5, { review: 'APPROVED', draft: true }),
        pr(6, { checks: 'pending' }),
      ],
      [{ number: 9, title: 'Bug', url: 'https://github.com/o/r/issues/9', updatedAt: '' }],
    );
    expect(items.map((i) => `${i.kind}:${i.number}`)).toEqual(['ci:1', 'changes:2', 'review:3', 'ready:4', 'issue:9']);
    expect(items[0].repo).toBe('r');
    expect(items[0].prompt).toContain('gh pr checks 1');
    expect(items[0].prompt).toContain('branch b1');
  });
});

describe('merge', () => {
  it('alerts again when an item disappears for a week and comes back', () => {
    const one = () => itemsFor('/w/r', [pr(7, { checks: 'failure' })], []);
    merge(one(), 0);
    merge([], 8 * 24 * 60 * 60_000);
    expect(merge(one(), 8 * 24 * 60 * 60_000 + 1)).toHaveLength(1);
  });
});

it('sends a review request as Needs you and a failed build or deploy as Failed', () => {
  const kinds = (['review', 'ci', 'deploy', 'ready', 'commit'] as const).map(pushKind);
  expect(kinds).toEqual(['needs', 'failed', 'failed', 'finished', 'finished']);
});
