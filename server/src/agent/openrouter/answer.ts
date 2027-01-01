import { z } from 'zod';
import { type Call, type Reply, SendError, type SendRequest, type Usage } from '../loop/types.js';
import { lostConnection, refusal } from './failure.js';

// Saved with an answer and sent back as it was. text: when that is all there was.
export type Reasoning = { details: Detail[] } | { text: string };
type Detail = Record<string, unknown>;

const piece = z.object({
  index: z.number().int().nonnegative().nullish(),
  id: z.string().nullish(),
  function: z.object({ name: z.string().nullish(), arguments: z.string().nullish() }).nullish(),
});
const chunk = z.object({
  error: z.unknown().optional(),
  choices: z
    .array(
      z.object({
        finish_reason: z.string().nullish(),
        delta: z
          .object({
            content: z.string().nullish(),
            reasoning: z.string().nullish(),
            reasoning_details: z.array(z.record(z.string(), z.unknown())).nullish(),
            tool_calls: z.array(piece).nullish(),
          })
          .nullish(),
      }),
    )
    .nullish(),
  usage: z.object({ prompt_tokens: z.number(), completion_tokens: z.number(), cost: z.number().nullish() }).nullish(),
});
type Delta = NonNullable<NonNullable<z.infer<typeof chunk>['choices']>[number]['delta']>;

async function* textOf(body: ReadableStream<Uint8Array>) {
  const reader = body.getReader();
  const decoder = new TextDecoder();
  try {
    while (true) {
      const { done, value } = await reader.read().catch(() => {
        throw lostConnection();
      });
      if (done) return;
      yield decoder.decode(value, { stream: true });
    }
  } finally {
    void reader.cancel().catch(() => undefined);
  }
}

// The data of each server-sent event. A line that starts with ':' only keeps the connection open.
async function* events(body: ReadableStream<Uint8Array>) {
  let rest = '';
  let data: string[] = [];
  for await (const text of textOf(body)) {
    const lines = (rest + text).split(/\r?\n/);
    rest = lines.pop() ?? '';
    for (const line of lines) {
      if (line.startsWith('data:')) data.push(line.slice(5).trimStart());
      if (line || !data.length) continue;
      yield data.join('\n');
      data = [];
    }
  }
}

// These come in parts, and every other field comes whole.
const IN_PARTS = new Set(['text', 'summary', 'data']);

class Details {
  private found = new Map<string, Detail>();

  add(part: Detail) {
    const key = typeof part.index === 'number' ? `${part.index} ${part.type}` : `new ${this.found.size}`;
    const before = this.found.get(key);
    if (!before) {
      this.found.set(key, { ...part });
      return;
    }
    for (const [name, value] of Object.entries(part)) {
      const old = before[name];
      if (IN_PARTS.has(name) && typeof old === 'string' && typeof value === 'string') before[name] = old + value;
      else if (value != null) before[name] = value;
    }
  }

  all() {
    return [...this.found.values()];
  }
}

const shownOf = (parts: Detail[]) =>
  parts
    .map((p) => p.text ?? p.summary)
    .filter((t) => typeof t === 'string')
    .join('');

export type Answer = Omit<Reply, 'usage'> & { usage: Usage | null; bytes: number };

class Reader {
  usage: Usage | null = null;
  finish: string | null = null;
  bytes = 0;
  private text = '';
  private thinking = '';
  private details = new Details();
  private calls = new Map<number, Call>();

  constructor(private to: Pick<SendRequest, 'onText' | 'onReasoning' | 'onPart'>) {}

  add(data: string) {
    const { error, choices, usage } = this.parse(data);
    if (usage) this.usage = { input: usage.prompt_tokens, output: usage.completion_tokens, cost: usage.cost ?? null };
    if (error != null) throw this.withUsage(refusal(null, error));
    const choice = choices?.[0];
    if (choice?.delta) this.delta(choice.delta);
    // The last chunk repeats it beside the usage.
    this.finish = choice?.finish_reason ?? this.finish;
  }

  private parse(data: string) {
    try {
      return chunk.parse(JSON.parse(data));
    } catch {
      throw this.withUsage(new SendError('OpenRouter sent an answer that could not be read.', { retry: true }));
    }
  }

  private delta({ content, reasoning, reasoning_details, tool_calls }: Delta) {
    const thinking = reasoning || shownOf(reasoning_details ?? []);
    let size = Buffer.byteLength(content ?? '') + Buffer.byteLength(thinking);
    for (const part of tool_calls ?? []) size += this.call(part);
    for (const part of reasoning_details ?? []) this.details.add(part);
    if (size || reasoning_details?.length || tool_calls?.length) this.to.onPart(size);
    this.bytes += size;
    if (thinking) this.to.onReasoning(thinking);
    this.thinking += thinking;
    if (content) this.to.onText(content);
    this.text += content ?? '';
  }

  private call({ index, id, function: fn }: z.infer<typeof piece>) {
    const at = index ?? 0;
    const call = this.calls.get(at) ?? { id: '', name: '', arguments: '' };
    this.calls.set(at, call);
    call.id ||= id ?? '';
    call.name ||= fn?.name ?? '';
    call.arguments += fn?.arguments ?? '';
    return Buffer.byteLength(fn?.arguments ?? '');
  }

  private withUsage(e: SendError) {
    const { retry, wait, passing } = e;
    return this.usage ? new SendError(e.message, { retry, wait, passing, usage: this.usage }) : e;
  }

  end(): Answer {
    if (this.finish === null) throw this.withUsage(lostConnection());
    if (this.finish === 'error') throw this.withUsage(refusal(null, undefined));
    if (this.finish === 'content_filter')
      throw this.withUsage(new SendError('The provider of this model stopped the answer with its content filter.'));
    const details = this.details.all();
    const reasoning: Reasoning | undefined = details.length
      ? { details }
      : this.thinking
        ? { text: this.thinking }
        : undefined;
    return {
      text: this.text,
      calls: [...this.calls.values()],
      reasoning,
      usage: this.usage,
      bytes: this.bytes,
      cut: this.finish === 'length',
    };
  }
}

// The stream of one request as a reply. usage: null when OpenRouter did not tell it.
export async function readAnswer(
  body: ReadableStream<Uint8Array>,
  to: Pick<SendRequest, 'onText' | 'onReasoning' | 'onPart'>,
): Promise<Answer> {
  const reader = new Reader(to);
  for await (const data of events(body)) {
    if (data === '[DONE]') break;
    reader.add(data);
  }
  return reader.end();
}
