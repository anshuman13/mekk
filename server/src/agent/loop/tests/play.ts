import type { ChatEvent } from '../../../../../shared/protocol.js';
import { limits } from '../limits.js';
import { runLoop } from '../loop.js';
import type { Call, Loop, Message, Reply, SendRequest, ToolOutput, UserMessage } from '../types.js';

type Step = Partial<Reply> | Error | ((request: SendRequest) => Promise<Partial<Reply>>);

export const never = () => Promise.withResolvers<never>().promise;
let ids = 0;
export const call = (name: string, args = '{}'): Call => ({ id: `c${++ids}`, name, arguments: args });
export const calls = (...names: string[]) => ({ calls: names.map((name) => call(name, JSON.stringify({ n: ++ids }))) });
export const user = (text: string): UserMessage => ({ role: 'user', text });
export const quick = { firstWait: 1, longestWait: 1, silence: 1000 };

export function play(
  steps: Step[],
  o: Partial<Loop> & { ran?: (call: Call) => ToolOutput | Promise<ToolOutput> } = {},
) {
  const asked: { messages: Message[]; tools: boolean }[] = [];
  const ran: string[] = [];
  const events: ChatEvent[] = [];
  const waits: number[] = [];
  const stop = new AbortController();
  const messages: Message[] = [user('go')];
  const run = runLoop({
    messages,
    signal: stop.signal,
    chat: { pushEvent: (e) => events.push(e), emit: () => undefined },
    save: () => undefined,
    take: () => [],
    waiting: () => false,
    onWait: (wait) => wait && waits.push(wait.ms),
    ...o,
    limits: { ...limits, ...quick, ...o.limits },
    async send(request) {
      const step = steps[Math.min(asked.length, steps.length - 1)];
      asked.push({ messages: structuredClone([...request.messages]), tools: request.tools });
      if (step instanceof Error) throw step;
      const reply = typeof step === 'function' ? await step(request) : step;
      if (reply.text) request.onText(reply.text);
      return { text: '', calls: [], cut: false, usage: { input: 1, output: 1, cost: 0 }, ...reply };
    },
    tools: {
      problem: (c) => (c.name === 'Wrong' ? 'No such tool' : null),
      reads: (name) => name === 'Read',
      edits: (name) => name === 'Edit',
      run: async (c) => {
        ran.push(c.name);
        return (await o.ran?.(c)) ?? { text: 'ok', isError: false };
      },
    },
  });
  return { run, asked, ran, events, waits, messages, stop };
}

export const results = (messages: Message[]) => messages.flatMap((m) => (m.role === 'tool' ? [m.text] : []));
export const openCalls = (messages: Message[]) => {
  const closed = new Set(messages.flatMap((m) => (m.role === 'tool' ? [m.id] : [])));
  return messages.flatMap((m) => (m.role === 'assistant' ? m.calls : [])).filter((c) => !closed.has(c.id));
};
