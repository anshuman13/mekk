import { expect, test } from 'bun:test';
import { limits } from '../limits.js';
import { type Reply, type SendRequest, SendError } from '../types.js';
import { calls, never, play } from './play.js';

test('an answer lost in the middle is asked for again and leaves nothing', async () => {
  const lost = async (r: SendRequest): Promise<Partial<Reply>> => {
    r.onText('half an ans');
    throw new SendError('connection lost', { retry: true });
  };
  const t = play([lost, { text: 'whole' }]);
  expect(await t.run).toMatchObject({ end: 'done', text: 'whole' });
  expect(t.messages.slice(1)).toMatchObject([{ role: 'assistant', text: 'whole' }]);
  expect(t.events.flatMap((e) => (e.kind === 'assistant' ? [e.text] : []))).toEqual(['whole']);
});

test('only an error that may pass is tried again, 5 times at most', async () => {
  const final = play([new SendError('no')]);
  expect(await final.run).toMatchObject({ end: 'failed', error: { message: 'no' } });
  expect(final.asked.length).toBe(1);

  const passing = play([new SendError('busy', { retry: true })]);
  expect((await passing.run).end).toBe('failed');
  expect(passing.asked.length).toBe(6);
});

test('the wait a provider asks for is followed, and a very long one ends the turn', async () => {
  const t = play([new SendError('busy', { retry: true, wait: 20 }), { text: 'ok' }]);
  await t.run;
  expect(t.waits).toEqual([20]);

  const long = play([new SendError('Busy.', { retry: true, wait: 1_500_000 })]);
  expect((await long.run).error?.message).toBe('Busy. Try again in 25 minutes.');
  expect(long.asked.length).toBe(1);
});

test('silence ends the turn, and a tool that takes longer does not', async () => {
  const short = { ...limits, silence: 30 };
  const silent = play([() => never()], { limits: short });
  expect((await silent.run).end).toBe('failed');
  expect(silent.asked.length).toBe(1);

  const slow = play([calls('Bash'), { text: 'done' }], {
    limits: short,
    ran: () => Bun.sleep(80).then(() => ({ text: 'ok', isError: false })),
  });
  expect((await slow.run).end).toBe('done');
});
