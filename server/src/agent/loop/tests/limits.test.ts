import { expect, test } from 'bun:test';
import { type Reply, type SendRequest, SendError } from '../types.js';
import { calls, openCalls, play } from './play.js';

test('200 steps end with one request without tools', async () => {
  const t = play([(r) => Promise.resolve(r.tools ? calls('Bash') : { text: 'half done' })]);
  expect(await t.run).toMatchObject({ end: 'steps', text: 'half done' });
  expect(t.asked.length).toBe(201);
  expect(t.asked.filter((a) => !a.tools).length).toBe(1);
});

test('$1 ends the turn, and so do 2 million tokens when no cost is told', async () => {
  const paid = play([() => Promise.resolve({ ...calls('Bash'), usage: { input: 1, output: 1, cost: 0.5 } })]);
  expect(await paid.run).toMatchObject({ end: 'cost', cost: 1 });
  expect(paid.asked.length).toBe(2);
  expect(openCalls(paid.messages)).toEqual([]);

  const untold = play([() => Promise.resolve({ ...calls('Bash'), usage: { input: 999_999, output: 1, cost: null } })]);
  expect(await untold.run).toMatchObject({ end: 'tokens', cost: null });
  expect(untold.asked.length).toBe(2);
});

test('lost answers count toward the tokens', async () => {
  const lost = async (r: SendRequest): Promise<Partial<Reply>> => {
    r.onPart(4_000_000);
    throw new SendError('lost', { retry: true });
  };
  const t = play([lost]);
  expect((await t.run).end).toBe('tokens');
  expect(t.asked.length).toBe(2);
});
