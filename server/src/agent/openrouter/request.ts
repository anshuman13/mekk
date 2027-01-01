import { randomUUID } from 'node:crypto';
import type { Effort } from '../../../../shared/protocol.js';
import type { RouterChoice, RouterModel } from '../../../../shared/workspace/openrouter.js';
import { limits } from '../loop/limits.js';
import { sizeOf, tokensIn } from '../loop/size.js';
import { type Call, type Message, type Send, SendError } from '../loop/types.js';
import { REPLY_RULES, WRITING_RULES } from '../tools/status.js';
import { type Reasoning, readAnswer } from './answer.js';
import { lostConnection, refusedResponse, tooLong } from './failure.js';
import { completion, requestModel } from './settings.js';

export type ToolSchema = { type: 'function'; function: { name: string; parameters: Record<string, unknown> } };

export type RouterRequest = {
  choice: RouterChoice;
  effort(): Effort | null;
  tools?: { readonly schemas: ToolSchema[]; prepare?(signal: AbortSignal): Promise<void> };
  // The model of the next request, and the tokens that request sends.
  onModel?(model: RouterModel, size: number): void;
};

const INSTRUCTIONS = { role: 'system', content: `${REPLY_RULES} ${WRITING_RULES}` };
// The reply limit of a model whose room is not known.
const SMALL_REPLY = 4096;
const SPARE = 0.05;
const SMALLEST_ROOM = 1000;

// The bytes that go along with the messages.
export const extraBytes = (schemas: ToolSchema[] = []) =>
  Buffer.byteLength(JSON.stringify(INSTRUCTIONS)) + Buffer.byteLength(JSON.stringify(schemas));

function wire(m: Message) {
  if (m.role === 'user') return { role: 'user', content: m.text };
  if (m.role === 'tool') return { role: 'tool', tool_call_id: m.id, content: m.text };
  const reasoning = m.reasoning as Reasoning | undefined;
  return {
    role: 'assistant',
    content: m.text || null,
    // DeepSeek refuses an empty list.
    ...(m.calls.length && {
      tool_calls: m.calls.map(({ id, name, arguments: args }) => ({
        id,
        type: 'function',
        function: { name, arguments: args },
      })),
    }),
    ...(reasoning &&
      ('details' in reasoning ? { reasoning_details: reasoning.details } : { reasoning: reasoning.text })),
  };
}

function replyLimit({ context, maxReply }: RouterModel, size: number) {
  const most = Math.min(maxReply ?? limits.replyTokens, limits.replyTokens);
  if (context === null) return maxReply ? most : SMALL_REPLY;
  const left = Math.floor(context * (1 - SPARE)) - size;
  if (left < Math.min(SMALLEST_ROOM, context / 10)) throw tooLong();
  return Math.min(most, left);
}

// A model may give an id twice, and then a result would belong to two calls.
function withNewIds(calls: Call[], messages: readonly Message[]) {
  const used = new Set(messages.flatMap((m) => (m.role === 'assistant' ? m.calls.map((c) => c.id) : [])));
  return calls.map((call) => {
    const id = call.id && !used.has(call.id) ? call.id : `call_${randomUUID()}`;
    used.add(id);
    return { ...call, id };
  });
}

async function post(body: string, signal: AbortSignal) {
  const response = await completion(body, signal).catch(() => {
    throw lostConnection();
  });
  if (!response.ok) throw await refusedResponse(response);
  if (!response.body) throw lostConnection();
  return response.body;
}

// The requests of one turn to the chosen model. The model list is read fresh before the first one.
export function openRouterSend(o: RouterRequest): Send {
  let fresh = true;
  async function current(signal: AbortSignal) {
    try {
      const model = await requestModel(o.choice, signal, fresh);
      fresh = false;
      return model;
    } catch (error) {
      if (error instanceof SendError) throw error;
      throw new SendError(error instanceof Error ? error.message : String(error));
    }
  }
  return async ({ messages, tools, signal, ...to }) => {
    const model = await current(signal);
    const free = model.billing === 'free';
    if (model.tools) await o.tools?.prepare?.(signal);
    const schemas = model.tools && tools && o.tools?.schemas.length ? o.tools.schemas : undefined;
    const size = sizeOf(messages, extraBytes(schemas));
    o.onModel?.(model, size);
    const effort = o.effort();
    const body = await post(
      JSON.stringify({
        model: model.id,
        messages: [INSTRUCTIONS, ...messages.map(wire)],
        stream: true,
        max_tokens: replyLimit(model, size),
        tools: schemas,
        ...(effort && model.efforts?.includes(effort) && { reasoning: { effort } }),
        provider: {
          allow_fallbacks: false,
          require_parameters: true,
          ...(free && { max_price: { prompt: 0, completion: 0, request: 0 } }),
        },
      }),
      signal,
    );
    const { bytes, ...answer } = await readAnswer(body, to);
    const usage = answer.usage ?? { input: size, output: tokensIn(bytes), cost: null };
    if (free && usage.cost)
      throw new SendError(`${model.id} is a free model but reported a cost, so the turn stopped.`, { usage });
    // A call without tools to run it is not answered.
    const calls = schemas ? withNewIds(answer.calls, messages) : [];
    return { ...answer, usage, calls };
  };
}
