import { expect, test } from 'bun:test';
import { calls, play } from './play.js';

test('a cut-off reply goes on 3 times at most, and its tool call never runs', async () => {
  const on = play([{ text: 'one ', cut: true }, { text: 'two' }]);
  expect(await on.run).toMatchObject({ end: 'done', text: 'one two' });

  const t = play([{ text: 'more', cut: true, ...calls('Bash') }]);
  expect((await t.run).end).toBe('cut');
  expect(t.asked.length).toBe(4);
  expect(t.ran).toEqual([]);
  expect(t.messages.flatMap((m) => (m.role === 'assistant' ? m.calls : []))).toEqual([]);
});

test('an empty reply is asked for again 2 times at most', async () => {
  const t = play([{}]);
  expect((await t.run).end).toBe('empty');
  expect(t.asked.length).toBe(3);
});
