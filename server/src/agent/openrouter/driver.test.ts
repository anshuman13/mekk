import { afterEach, beforeEach, expect, spyOn, test } from 'bun:test';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { waitFor } from '../../../../testing.js';
import { AgentSession } from '../../session/session.js';
import { limits } from '../loop/limits.js';
import type { ToolOutput } from '../loop/types.js';
import { nativeDriver } from './driver.js';
import { transcripts } from './saved.js';
import { nativeSettings } from './settings.js';
import { nativeStrategy } from './strategy.js';
import { type RouterTools, routerTools } from './tools.js';

const key = 'fake-openrouter-sentinel';
const selection = { id: 'sample/chat:free', billing: 'free' };
const data = [{ id: selection.id, pricing: { prompt: '0', completion: '0' }, supported_parameters: ['tools'] }];
type Message = { role: string; content?: string; tool_call_id?: string };
const requests: { model: string; messages: Message[] }[] = [];
const replies: Response[] = [];
let ran: string[] = [];
let root: string;
let api: ReturnType<typeof spyOn>;

beforeEach(async () => {
  root = mkdtempSync(join(tmpdir(), 'native-driver-'));
  ran = [];
  const fake = async (url: unknown, init?: RequestInit) => {
    if (String(url).endsWith('/models')) return Response.json({ data });
    requests.push(JSON.parse(String(init?.body)));
    const reply = replies.shift();
    if (!reply) throw new Error('unscripted request');
    return reply;
  };
  api = spyOn(globalThis, 'fetch').mockImplementation(Object.assign(fake, { preconnect: fetch.preconnect }));
  await nativeSettings.save({ key, selection });
});
afterEach(async () => {
  api.mockRestore();
  await nativeSettings.save({ key: null, selection: null });
  replies.length = requests.length = 0;
  rmSync(root, { recursive: true, force: true });
});

const reply = (delta: unknown, finish_reason: string) =>
  new Response(`data: ${JSON.stringify({ choices: [{ delta, finish_reason }] })}\n\ndata: [DONE]\n\n`);
const say = (content: string) => reply({ content }, 'stop');
const act = (id: string, name = 'Look', input: unknown = {}) =>
  reply({ tool_calls: [{ index: 0, id, function: { name, arguments: JSON.stringify(input) } }] }, 'tool_calls');

const toolsOf = (run: () => Promise<ToolOutput>): RouterTools => ({
  schemas: [{ type: 'function', function: { name: 'Look', parameters: {} } }],
  problem: () => null,
  reads: () => false,
  edits: () => false,
  run(call) {
    ran.push(call.id);
    return run();
  },
});

function open(tools: RouterTools, o: { steps?: number; resume?: string } = {}) {
  const budget = { ...limits, firstWait: 1, longestWait: 1, steps: o.steps ?? limits.steps };
  return new AgentSession(root, (host) => nativeDriver(host, tools, budget, o.resume), o.resume ?? null);
}
const idle = (s: AgentSession) => waitFor(() => expect(s.state.session.running).toBe(false));
const never = () => Promise.withResolvers<never>().promise;
const results = (s: AgentSession) => s.state.events.filter((e) => e.kind === 'result');
const sent = (n: number, role: string) => requests[n].messages.filter((m) => m.role === role).map((m) => m.content);

test('a crash between a call and its result asks for a review, and a finished call never runs again', async () => {
  replies.push(act('a'), act('b'));
  let n = 0;
  const s = open(toolsOf(() => (n++ ? never() : Promise.resolve({ text: 'done a', isError: false }))));
  s.sendPrompt('go');
  await waitFor(() => expect(ran).toEqual(['a', 'b']));
  const id = s.state.session.sessionId ?? '';

  const back = open(toolsOf(never), { resume: id });
  await back.loadHistory();
  expect(results(back).at(-1)).toMatchObject({ isError: true, text: expect.stringContaining('Unknown tool outcome') });
  back.sendPrompt('go on');
  await idle(back);
  expect(results(back).at(-1)).toMatchObject({ isError: true, text: expect.stringContaining('/clear') });
  expect(requests).toHaveLength(2);
  expect(ran).toEqual(['a', 'b']);
  back.close();
  s.close();
});

test('a stop during a tool, and the next message works', async () => {
  replies.push(act('a'), say('fine'));
  const s = open(toolsOf(never));
  s.sendPrompt('go');
  await waitFor(() => expect(ran).toEqual(['a']));
  await s.interrupt();
  await idle(s);
  s.sendPrompt('again');
  await waitFor(() => expect(results(s)).toHaveLength(2));
  expect(results(s)).toMatchObject([{ isError: false }, { text: 'fine' }]);
  expect(sent(1, 'tool')).toEqual(['Stopped']);
  s.close();
});

test('at a limit a waiting message stays waiting, and Continue goes on with what was done', async () => {
  const { promise, resolve } = Promise.withResolvers<ToolOutput>();
  replies.push(act('a'), say('half done'), say('all done'));
  const s = open(
    toolsOf(() => promise),
    { steps: 1 },
  );
  s.sendPrompt('go');
  await waitFor(() => expect(ran).toEqual(['a']));
  await s.queueNext('later', 'later');
  resolve({ text: 'looked', isError: false });
  await idle(s);
  expect(results(s)).toMatchObject([{ isError: true, text: expect.stringContaining('limit of 1 steps') }]);
  expect(s.waiting.messages).toEqual([{ id: 'later', text: 'later' }]);
  expect(requests).toHaveLength(2);
  s.sendPrompt('Continue');
  await waitFor(() => expect(requests).toHaveLength(3));
  expect(sent(2, 'tool')).toEqual(['looked']);
  expect(sent(2, 'user')).not.toContain('later');
  s.close();
});

test('a message sent mid-turn is in the next request once', async () => {
  const { promise, resolve } = Promise.withResolvers<ToolOutput>();
  replies.push(act('a'), say('done'));
  const s = open(toolsOf(() => promise));
  s.sendPrompt('go');
  await waitFor(() => expect(ran).toEqual(['a']));
  await s.queueNext('and this', 'second');
  await s.queueNext('not this', 'third');
  await s.waiting.remove('third');
  resolve({ text: 'ok', isError: false });
  await idle(s);
  expect(sent(1, 'user')).toEqual(['go', 'and this']);
  expect(requests).toHaveLength(2);
  expect(s.waiting.messages).toEqual([]);
  s.close();
});

test('an approved edit runs once', async () => {
  const file = join(root, 'sample.txt');
  writeFileSync(file, 'old');
  const input = { file_path: 'sample.txt', old_string: 'old', new_string: 'old changed' };
  replies.push(act('edit', 'Edit', input), say('done'));
  const s = new AgentSession(root, (host) => nativeDriver(host, routerTools(host)));
  s.sendPrompt('edit');
  await waitFor(() => expect(s.state.pending).toHaveLength(1));
  const { id } = s.state.pending[0];
  expect(readFileSync(file, 'utf8')).toBe('old');
  s.answerPermission(id, true, false, undefined, true);
  s.answerPermission(id, true, false, undefined, true);
  await idle(s);
  expect(readFileSync(file, 'utf8')).toBe('old changed');
  expect(sent(1, 'tool')).toEqual(['Edited\n']);
  s.close();
});

test('a bare model id is no consent to pay', async () => {
  const s = new AgentSession(root, nativeStrategy.driver(root));
  s.start();
  await expect(s.setModel('other/manual')).rejects.toThrow('confirm billing');
  expect(s.state.session.model).toBe(selection.id);
  s.close();
});

test('the key is not in a saved chat, also when a tool prints it', async () => {
  replies.push(act('a'), say('done'));
  const s = open(toolsOf(async () => ({ text: `key=${key}`, isError: false })));
  s.sendPrompt('go');
  await idle(s);
  const id = s.state.session.sessionId ?? '';
  expect(readFileSync(transcripts.path(id) ?? '', 'utf8')).not.toContain(key);
  expect(JSON.stringify([s.state.events, requests])).not.toContain(key);
  s.close();
});
