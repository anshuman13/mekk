import { expect, it } from 'bun:test';
import { newBuild } from './engine.js';
import { stateOf } from './features.js';
import { resultOf } from './result.js';
import { Play } from './testPlay.js';
import type { StepOut } from './types.js';

const PLAN = 1001;

// Two features whose tasks are not written yet.
function two(until?: number) {
  const p = new Play([], 3);
  p.b = newBuild([], 3, undefined, [
    { id: 'a', name: 'First', tasks: [], unplanned: true },
    { id: 'b', name: 'Second', tasks: [], unplanned: true },
  ]);
  if (until) p.b.until = until;
  p.all = [];
  p.send({ kind: 'begin' });
  return p;
}
const states = (p: Play) => p.b.features.map((f) => stateOf(p.b, f));
const texts = (p: Play) => p.b.tasks.map((t) => t.text);

// The planning hands in, and the runner writes the task of its feature in the spec.
function hands(p: Play, out: StepOut = {}, n = PLAN) {
  p.send({ kind: 'step_done', ...p.live(n), out });
  const items = (p.b.adding ?? []).flatMap((a) => ('text' in a ? [{ id: a.id, text: a.text }] : []));
  if (items.length) p.send({ kind: 'added', items, found: items.map(({ text }) => ({ text, files: [] })) });
}

it('plans a feature when its turn comes, and builds it as one task', () => {
  const p = two();
  expect([states(p), texts(p)]).toEqual([['running', 'waiting'], []]);
  hands(p);
  expect([p.b.features[0].tasks, texts(p)]).toEqual([[1], ['First']]);
  p.finish(1);
  expect(states(p)).toEqual(['done', 'running']);
  hands(p, {}, PLAN + 1);
  p.finish(2);
  expect(p.b.status).toBe('done');
});

it('builds a feature also when its planning failed', () => {
  const p = two();
  hands(p, { problem: 'It stalled twice' });
  expect(texts(p)).toEqual(['First']);
  expect(p.b.features[0].unplanned).toBeUndefined();
});

it('goes on with the next feature while the planning of one waits for you', () => {
  const p = two();
  const answers = [{ text: 'Keep', result: 'Nothing is lost' }];
  p.send({ kind: 'task_blocked', ...p.live(PLAN), needs: { text: 'Delete the old rows?', answers } });
  hands(p, {}, PLAN + 1);
  expect(texts(p)).toEqual(['Second']);
  p.finish(1);
  expect(p.b.status).toBe('running');
  p.send({ kind: 'answer', task: PLAN, text: 'Keep' });
  hands(p);
  p.finish(2);
  expect([p.b.status, ...states(p)]).toEqual(['done', 'done', 'done']);
});

it('plans nothing for a feature you leave out, also while it is planned', () => {
  const p = two();
  p.send({ kind: 'leave_out', feature: 'b' });
  p.send({ kind: 'leave_out', feature: 'a' });
  expect([p.b.status, texts(p)]).toEqual(['done', []]);
});

it('says which features were not started before the stop time, and builds them when you ask', () => {
  const p = two(20_000);
  hands(p);
  p.at = 30_000;
  p.finish(1);
  expect(p.b.status).toBe('done');
  const saved = { id: 'x', title: 'Demo', cwd: '/x', home: '/x', spec: 's.md', startedAt: 1, bases: {}, build: p.b };
  const { parts, left } = resultOf(saved as never);
  expect(parts.map((x) => x.state)).toEqual(['done', 'aside']);
  expect(left.map((l) => l.title)).toEqual(['Second']);
  p.send({ kind: 'build_rest' });
  hands(p, {}, PLAN + 1);
  p.finish(2);
  expect([p.b.status, ...states(p)]).toEqual(['done', 'done', 'done']);
});

const groups = [
  { name: 'Server', after: [] },
  { name: 'Page', after: ['Server'] },
];

it('builds the other groups of a feature that has started, also after the stop time', () => {
  const p = two(20_000);
  hands(p, { groups });
  expect(texts(p)).toEqual(['First: Server', 'First: Page']);
  expect(p.kinds(2)).toEqual([]);
  p.at = 30_000;
  p.finish(1);
  expect(p.task(2).step).toBe('build');
  p.finish(2);
  expect([p.b.status, ...states(p)]).toEqual(['done', 'done', 'waiting']);
});
