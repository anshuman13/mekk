import { afterEach, beforeEach, expect, spyOn, test } from 'bun:test';
import type { RouterChoice } from '../../../../shared/workspace/openrouter.js';
import type { Message } from '../loop/types.js';
import { openRouterSend } from './request.js';
import { nativeSettings } from './settings.js';

const key = 'fake-request-sentinel';
const free: RouterChoice = { id: 'sample/chat:free', billing: 'free' };
const paid: RouterChoice = { id: 'sample/chat', billing: 'paid' };
const zero = { prompt: '0', completion: '0' };
const cost = { prompt: '0.001', completion: '0.001' };
const listed = [
  { id: free.id, pricing: zero, context_length: 100_000, supported_parameters: ['tools'] },
  { id: paid.id, pricing: cost, context_length: 100_000, supported_parameters: ['tools'] },
];
let data: unknown[] = listed;
let replies: Response[] = [];
// biome-ignore lint/suspicious/noExplicitAny: the body of a request
let bodies: any[] = [];

const api = spyOn(globalThis, 'fetch');
beforeEach(async () => {
  [data, replies, bodies] = [listed, [], []];
  const fake = async (url: unknown, init?: RequestInit) => {
    if (String(url).endsWith('/models')) return Response.json({ data });
    bodies.push(JSON.parse(String(init?.body)));
    const reply = replies.shift();
    if (!reply) throw new Error(key);
    return reply;
  };
  api.mockImplementation(Object.assign(fake, { preconnect: fetch.preconnect }));
  await nativeSettings.save({ key, selection: free });
});
afterEach(() => nativeSettings.save({ key: null, selection: null }));

const tools = { schemas: [{ type: 'function' as const, function: { name: 'Read', parameters: {} } }] };
const sse = (...chunks: unknown[]) =>
  new Response([': OPENROUTER PROCESSING', ...chunks.map((c) => `data: ${JSON.stringify(c)}`), ''].join('\n\n'));
const delta = (d: unknown, finish_reason?: string) => ({ choices: [{ delta: d, finish_reason }] });
const usage = (usd: number) => ({ usage: { prompt_tokens: 5, completion_tokens: 1, cost: usd } });
const refuse = (status: number, message = 'no') => Response.json({ error: { code: status, message } }, { status });

function send(choice: RouterChoice, messages: Message[] = [{ role: 'user', text: 'go' }]) {
  return openRouterSend({ choice, effort: () => null, tools })({
    messages,
    tools: true,
    signal: new AbortController().signal,
    onText: () => undefined,
    onReasoning: () => undefined,
    onPart: () => undefined,
  });
}

test('a free model always sends a price cap of 0, and a reported cost ends it', async () => {
  replies = [sse({ ...delta({ content: 'hi' }, 'stop'), ...usage(0) }), sse({ ...delta({}, 'stop'), ...usage(0.01) })];
  expect(await send(free)).toMatchObject({ text: 'hi', usage: { cost: 0 } });
  expect(bodies[0].provider.max_price).toEqual({ prompt: 0, completion: 0, request: 0 });
  await expect(send(free)).rejects.toMatchObject({ retry: false, usage: { cost: 0.01 } });
});

test('a model whose billing changed sends nothing', async () => {
  data = [{ ...listed[0], pricing: cost }];
  await expect(send(free)).rejects.toThrow('billing changed');
  expect(bodies).toEqual([]);
});

test('reasoning and a call in pieces come back whole and go out unchanged', async () => {
  const thought = { type: 'reasoning.text', index: 0, format: 'x' };
  replies = [
    sse(
      delta({ reasoning: 'let ', reasoning_details: [{ ...thought, text: 'let ' }] }),
      delta({ reasoning: 'me', reasoning_details: [{ ...thought, text: 'me', signature: 'sig' }] }),
      delta({ tool_calls: [{ index: 0, id: 'a', function: { name: 'Read', arguments: '{"x"' } }] }),
      delta({ tool_calls: [{ index: 0, function: { arguments: ':1}' } }] }, 'tool_calls'),
    ),
    sse(delta({ content: 'ok' }, 'stop')),
  ];
  const { text, calls, reasoning } = await send(paid);
  expect(calls).toEqual([{ id: 'a', name: 'Read', arguments: '{"x":1}' }]);
  await send(paid, [
    { role: 'user', text: 'go' },
    { role: 'assistant', text, calls, reasoning },
    { role: 'tool', id: 'a', text: 'done' },
  ]);
  const [, , said] = bodies[1].messages;
  expect(said.reasoning_details).toEqual([{ ...thought, text: 'let me', signature: 'sig' }]);
  expect(said.tool_calls).toEqual([{ id: 'a', type: 'function', function: { name: 'Read', arguments: '{"x":1}' } }]);
});

test('a call id that was used before gets a new one', async () => {
  replies = [sse(delta({ tool_calls: [{ index: 0, id: 'a', function: { name: 'Read', arguments: '{}' } }] }, 'stop'))];
  const before: Message = { role: 'assistant', text: '', calls: [{ id: 'a', name: 'Read', arguments: '{}' }] };
  const { calls } = await send(paid, [before, { role: 'tool', id: 'a', text: 'done' }]);
  expect(calls[0].id).not.toBe('a');
});

test('only a failure that may pass can be tried again', async () => {
  const held = new Response('{}', { status: 402, headers: { 'retry-after': '3' } });
  replies = [refuse(402), held, refuse(400), refuse(503), sse(delta({ content: 'half' }))];
  await expect(send(paid)).rejects.toMatchObject({
    message: 'OpenRouter has no credit left. Add some and try again.',
    retry: false,
  });
  await expect(send(paid)).rejects.toMatchObject({ retry: true, wait: 3000 });
  await expect(send(paid)).rejects.toMatchObject({ retry: false });
  await expect(send(paid)).rejects.toMatchObject({ retry: true });
  // A stream that ends without a finish_reason.
  await expect(send(paid)).rejects.toMatchObject({ retry: true });
});

test('the key is in no error', async () => {
  replies = [refuse(400, `bad ${key}`), sse({ error: { code: 400, message: `bad ${key}` } })];
  for (let i = 0; i < 3; i++) {
    const error = await send(paid).catch((e) => e);
    expect(error).toBeInstanceOf(Error);
    expect(String(error)).not.toContain(key);
  }
});
