import { randomUUID } from 'node:crypto';
import { clipResult, toolUseEvent } from '../steps.js';
import type { Call, Limit, Loop, Message, ToolOutput } from './types.js';

// What the calls of a turn were so far.
export type CallCounts = { wrong: number; equal: Map<string, { text: string; times: number }> };
export const newCounts = (): CallCounts => ({ wrong: 0, equal: new Map() });

type Calls = Pick<Loop, 'tools' | 'limits' | 'signal' | 'chat'> & { add(m: Message): void; counts: CallCounts };

// A result for every call that has none, since a provider refuses a chat with an open call.
export function closeCalls(messages: readonly Message[], text: string): Message[] {
  const open = new Set<string>();
  for (const m of messages) {
    if (m.role === 'assistant') for (const call of m.calls) open.add(call.id);
    if (m.role === 'tool') open.delete(m.id);
  }
  return [...open].map((id) => ({ role: 'tool', id, text }));
}

// The result, or null when the user stopped first. A tool that ignores the signal is left behind.
async function runOne({ tools, signal }: Calls, call: Call): Promise<ToolOutput | null> {
  if (signal.aborted) return null;
  const stopped = Promise.withResolvers<null>();
  const stop = () => stopped.resolve(null);
  signal.addEventListener('abort', stop, { once: true });
  try {
    return await Promise.race([tools.run(call, signal), stopped.promise]);
  } catch (error) {
    return signal.aborted ? null : { text: error instanceof Error ? error.message : String(error), isError: true };
  } finally {
    signal.removeEventListener('abort', stop);
  }
}

// The same call with the same result leads nowhere. An edit can change what every call gives.
function timesEqual({ tools, counts }: Calls, call: Call, { text, isError }: ToolOutput) {
  if (tools.edits(call.name) && !isError) {
    counts.equal.clear();
    return 1;
  }
  const key = JSON.stringify([call.name, call.arguments]);
  const before = counts.equal.get(key);
  const times = before?.text === text ? before.times + 1 : 1;
  counts.equal.set(key, { text, times });
  return times;
}

function finish(o: Calls, call: Call, result: ToolOutput | null): Limit | null {
  const { text, isError } = result ?? { text: 'Stopped', isError: true };
  const times = result ? timesEqual(o, call, result) : 1;
  const note =
    times >= o.limits.equalWarn
      ? `\n\n[This same call gave this same result ${times} times. Try something else, or say what stops you.]`
      : '';
  o.add({ role: 'tool', id: call.id, text: text + note });
  o.chat.pushEvent({
    id: randomUUID(),
    kind: 'tool_result',
    toolUseId: call.id,
    ...clipResult(text),
    isError,
    ...(!result && { stopped: true }),
    at: Date.now(),
  });
  return times >= o.limits.equalStop ? 'equal' : null;
}

// Runs these together. Each is saved as started before any of them runs, and the results are saved in the order asked.
async function runTogether(o: Calls, calls: Call[]): Promise<Limit | null> {
  for (const call of calls) o.chat.pushEvent(toolUseEvent(call.id, call.name, JSON.parse(call.arguments), Date.now()));
  const results = await Promise.all(calls.map((call) => runOne(o, call)));
  const ends = calls.map((call, i) => finish(o, call, results[i]));
  return ends.find((end) => end) ?? null;
}

// The calls of one reply. Reads that follow each other run together, and everything else alone.
export async function runCalls(o: Calls, calls: Call[]): Promise<Limit | null> {
  for (let i = 0; i < calls.length; ) {
    o.signal.throwIfAborted();
    const problem = o.tools.problem(calls[i]);
    if (problem !== null) {
      o.add({ role: 'tool', id: calls[i++].id, text: problem });
      if (++o.counts.wrong >= o.limits.wrongCalls) return 'wrong';
      continue;
    }
    o.counts.wrong = 0;
    const together = [calls[i++]];
    const readsNext = () => i < calls.length && o.tools.reads(calls[i].name) && o.tools.problem(calls[i]) === null;
    if (o.tools.reads(together[0].name)) while (readsNext()) together.push(calls[i++]);
    const end = await runTogether(o, together);
    if (end) return end;
  }
  o.signal.throwIfAborted();
  return null;
}
