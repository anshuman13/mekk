import { afterAll, describe, expect, test, vi } from 'bun:test';
import { profileOf } from '../../settings.js';

const hub = { rows: vi.fn(), push: vi.fn() };
// Bun keeps a module mock for every later test file, so the real module goes back after this one. A module first
// imported by a later file can still get this mock, so it also hands every call to the real module once this file ends.
const realModule = { ...(await import('../../integrations/assistant.js')) };
let mocked = true;
afterAll(() => {
  mocked = false;
  vi.mock('../../integrations/assistant.js', () => realModule);
});
vi.mock('../../integrations/assistant.js', () => ({
  ...realModule,
  hubRows: (...a: Parameters<typeof realModule.hubRows>) => (mocked ? hub.rows(...a) : realModule.hubRows(...a)),
  hubPush: (...a: Parameters<typeof realModule.hubPush>) => (mocked ? hub.push(...a) : realModule.hubPush(...a)),
}));
const { boardTool, jobsTool, meetingsTool, tasksTool } = await import('./data.js');

const cwd = '/tmp';
const profile = profileOf(cwd);
const ctx = { cwd } as never;
const now = Date.now();
type Pushed = { table: string; id: string; fields: Record<string, unknown> };
const pushed = () => hub.push.mock.calls.map((c) => (c as unknown as [Pushed[]])[0][0]);
const holds = (tables: Record<string, Record<string, unknown>[]>) => {
  hub.push.mockClear();
  hub.rows.mockImplementation(async (t: string) => (tables[t] ?? []).map((r) => ({ profile, updated_at: now, ...r })));
};

test('a task that is there already is not added again', async () => {
  const old = (days: number) => now - days * 86_400_000;
  holds({
    items: [
      { id: 'o', status: 'open', title: 'Review the quarterly budget draft' },
      { id: 'd', status: 'dismissed', title: 'Book flights to Bergen conference', updated_at: old(1) },
      { id: 'x', status: 'done', title: 'Renew passport application form', updated_at: old(40) },
      { id: 'u', status: 'unassigned', title: 'Create the Slack channel for prompts', updated_at: old(40) },
      { id: 't', status: 'open', title: null, text: 'Send the deck\nto Ada' },
    ],
  });
  const add = (a: object) => tasksTool.handler({ do: 'add', ...a } as never, ctx);
  expect(await add({ title: 'review quarterly budget draft' })).toBe(
    'Already tracked: Review the quarterly budget draft [o] (open)',
  );
  expect(await add({ title: 'Book flights for the Bergen conference', status: 'suggested' })).toMatch(/\[d\]/);
  expect(await add({ title: 'Create Slack channel for prompts' })).toMatch(/\[u\]/);
  expect(await add({ title: 'Send the deck' })).toMatch(/\[t\]/);
  expect(hub.push).not.toHaveBeenCalled();
  expect(await add({ title: 'Renew passport application form' })).toMatch(/^Added/);
  expect(await add({ title: 'Review the quarterly budget draft', kind: 'note' })).toMatch(/^Added/);
  expect(pushed().map((p) => p.fields.status)).toEqual(['open', 'note']);
});

test('a new task of the Board lands in Unrefined, and a moved one where it goes', async () => {
  holds({ items: [{ id: 'c', status: 'card', title: 'Print labels', board: 'planned', group_name: 'Shop' }] });
  await boardTool.handler({ do: 'add', title: 'Search by voice', column: 'building', parent: 'c' }, ctx);
  await boardTool.handler({ do: 'change', id: 'c', column: 'building' }, ctx);
  expect(pushed()[0].fields).toEqual({
    title: 'Search by voice',
    group_name: 'Shop',
    parent: 'c',
    status: 'card',
    board: 'ideas',
  });
  expect(pushed()[1]).toMatchObject({ id: 'c', fields: { board: 'building' } });
});

test('a task that a build adds by itself is marked as an idea', async () => {
  holds({ items: [] });
  await boardTool.handler({ do: 'add', title: 'Search by voice' }, { cwd, host: { task: {} } } as never);
  expect(pushed()[0].fields).toMatchObject({ board: 'ideas', idea: 1 });
});

test('each tool finds and changes only what is its own', async () => {
  holds({
    items: [
      { id: 'c', status: 'card', title: 'Print labels', board: 'planned', group_name: 'Shop' },
      { id: 'o', status: 'open', title: 'Print the menu' },
    ],
  });
  expect(await boardTool.handler({ do: 'find', query: 'print', project: 'shop' }, ctx)).toBe(
    '{"id":"c","project":"Shop","column":"planned","title":"Print labels"}',
  );
  expect(await tasksTool.handler({ do: 'find', query: 'print' }, ctx)).toMatch(/^{"id":"o"[^\n]+$/);
  expect(await boardTool.handler({ do: 'change', id: 'o', title: 'x' }, ctx)).toMatch(/Nothing on the Board/);
  expect(await tasksTool.handler({ do: 'change', id: 'c', status: 'done' }, ctx)).toMatch(/No task or note/);
  expect(hub.push).not.toHaveBeenCalled();
});

test('what has to be done after a meeting is a task of that meeting', async () => {
  holds({
    meetings: [{ id: 'm', title: 'Weekly', decisions: '["Ship it"]' }],
    items: [{ id: 'i', status: 'open', title: 'Send notes', meeting_id: 'm' }],
  });
  const seen = JSON.parse(await meetingsTool.handler({ do: 'find', id: 'm' }, ctx));
  expect(seen).toMatchObject({ decisions: ['Ship it'], actions: [{ id: 'i', title: 'Send notes' }] });
  const actions = [{ id: 'i', title: 'Send the notes' }, { title: 'Order the paper cups' }];
  await meetingsTool.handler({ do: 'change', id: 'm', actions }, ctx);
  expect(pushed()).toMatchObject([
    { table: 'items', id: 'i', fields: { title: 'Send the notes' } },
    { table: 'items', fields: { title: 'Order the paper cups', status: 'open', meeting_id: 'm' } },
  ]);
});

describe('jobs', () => {
  const change = (a: object, c: object = {}) =>
    jobsTool.handler({ do: 'change', ...a } as never, { cwd, ...c } as never);
  test('one that may write code is changed on its own page only', async () => {
    holds({
      jobs: [
        { id: 'a', repo: '/r' },
        { id: 'b', repo: null },
      ],
    });
    expect(await change({ id: 'a', prompt: 'x' })).toBe('A job with a repo is changed on the job page only.');
    expect(await change({ id: 'b', schedule: 'daily 07:00' })).toBe('Changed.');
    expect(pushed().map((p) => p.fields)).toEqual([{ schedule: 'daily 07:00', next_run_at: null }]);
  });
  test('a schedule that never runs is refused', async () => {
    holds({ jobs: [{ id: 'b' }] });
    expect(await change({ id: 'b', schedule: '16 20 1 11' })).toMatch(/never runs/);
  });
  test('a chat that runs by itself changes none', async () => {
    expect(await change({ id: 'b', prompt: 'x' }, { unattended: true })).toBe(
      'An unattended chat cannot create or change jobs.',
    );
  });
});
