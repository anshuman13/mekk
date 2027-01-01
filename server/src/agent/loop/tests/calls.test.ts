import { expect, test } from 'bun:test';
import type { Message } from '../types.js';
import { call, calls, never, openCalls, play, results, user } from './play.js';

test('a wrong call goes back and the corrected one runs', async () => {
  const t = play([calls('Wrong'), calls('Bash'), { text: 'done' }]);
  expect((await t.run).end).toBe('done');
  expect(results(t.messages)).toEqual(['No such tool', 'ok']);
  expect(t.ran).toEqual(['Bash']);
});

test('five wrong calls in a row end the turn', async () => {
  const t = play([() => Promise.resolve(calls('Wrong', 'Wrong'))]);
  expect((await t.run).end).toBe('wrong');
  expect(t.asked.length).toBe(3);
  expect(openCalls(t.messages)).toEqual([]);
});

test('three equal results warn, five stop, and an edit starts the count again', async () => {
  const same = () => Promise.resolve({ calls: [call('Bash', '{"a":1}')] });
  const t = play([same]);
  expect((await t.run).end).toBe('equal');
  expect(results(t.messages).map((text) => text.includes('same result'))).toEqual([false, false, true, true, true]);

  const edited = play([same, same, calls('Edit'), same, same, { text: 'done' }]);
  await edited.run;
  expect(results(edited.messages).every((text) => text === 'ok')).toBe(true);
});

test('reads run together, and a message sent meanwhile comes after all results', async () => {
  const waiting = [user('and this')];
  let running = 0;
  let most = 0;
  const t = play([calls('Read', 'Read', 'Bash'), { text: 'done' }], {
    waiting: () => waiting.length > 0,
    take: () => waiting.splice(0),
    ran: async (c) => {
      most = Math.max(most, ++running);
      await Bun.sleep(5);
      if (c.name === 'Bash') expect(running).toBe(1);
      running--;
      return { text: c.id, isError: false };
    },
  });
  await t.run;
  expect(most).toBe(2);
  const first = t.messages[1] as Extract<Message, { role: 'assistant' }>;
  expect(results(t.messages)).toEqual(first.calls.map((c) => c.id));
  expect(t.messages.map((m) => m.role)).toEqual(['user', 'assistant', 'tool', 'tool', 'tool', 'user', 'assistant']);
});

test('a stop waits for no tool and leaves no call without a result', async () => {
  const t = play([calls('Bash', 'Edit')], { ran: () => never() });
  while (!t.ran.length) await Bun.sleep(1);
  t.stop.abort();
  expect((await t.run).end).toBe('stopped');
  expect(results(t.messages)).toEqual(['Stopped', 'Stopped']);
  expect(t.ran).toEqual(['Bash']);
});
