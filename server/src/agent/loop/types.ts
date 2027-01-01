import type { LiveHost } from '../liveText.js';
import type { Limits } from './limits.js';

export type Call = { id: string; name: string; arguments: string };
// What one request used. cost: null when the provider does not say.
export type Usage = { input: number; output: number; cost: number | null };

export type UserMessage = { role: 'user'; text: string };
export type Message =
  | UserMessage
  // reasoning: what the provider's own request needs back, which the loop never looks into.
  | { role: 'assistant'; text: string; calls: Call[]; reasoning?: unknown; usage?: Usage }
  | { role: 'tool'; id: string; text: string };

// cut: it ended at its length limit.
export type Reply = { text: string; calls: Call[]; reasoning?: unknown; usage: Usage; cut: boolean };

export type SendRequest = {
  messages: readonly Message[];
  // False for the last request of a turn, which may only answer.
  tools: boolean;
  signal: AbortSignal;
  onText(text: string): void;
  onReasoning(text: string): void;
  // Any part of an answer came, also one that shows nothing, with its size in bytes.
  onPart(bytes: number): void;
};
// One request to a provider, without a retry. It throws a SendError when it fails.
export type Send = (request: SendRequest) => Promise<Reply>;

// retry: the same request may work a little later, after `wait` ms at least. passing: as in TurnResult. usage: what the
// failed request used, when the provider said so.
export class SendError extends Error {
  readonly retry: boolean;
  readonly wait?: number;
  readonly passing?: string;
  readonly usage?: Usage;

  constructor(message: string, o: { retry?: boolean; wait?: number; passing?: string; usage?: Usage } = {}) {
    super(message);
    this.retry = o.retry ?? false;
    this.wait = o.wait;
    this.passing = o.passing;
    this.usage = o.usage;
  }
}

export type ToolOutput = { text: string; isError: boolean };
export type LoopTools = {
  // What is wrong with the name or the arguments, for the model to correct.
  problem(call: Call): string | null;
  run(call: Call, signal: AbortSignal): Promise<ToolOutput>;
  // Runs beside other reads of the same step.
  reads(name: string): boolean;
  edits(name: string): boolean;
};

export type Loop = {
  send: Send;
  tools: LoopTools;
  limits: Limits;
  // Grows as the turn goes on.
  messages: Message[];
  signal: AbortSignal;
  // Shows the events. An assistant event that no longer streams is final.
  chat: LiveHost;
  save(message: Message): void;
  // The messages that wait, which then belong to this turn.
  take(): UserMessage[];
  waiting(): boolean;
  // Waits before it asks again, null when the wait is over.
  onWait(wait: { why: string; ms: number } | null): void;
  // The bytes of the instructions and the tools.
  extra?: number;
};

export type Limit = 'steps' | 'cost' | 'tokens' | 'cut' | 'empty' | 'wrong' | 'equal';
export type LoopEnd = {
  end: 'done' | 'stopped' | 'failed' | Limit;
  error?: Error;
  text: string;
  input: number;
  output: number;
  cost: number | null;
};

// Thrown inside the loop, to end the turn at a limit.
export class LimitReached extends Error {
  constructor(readonly limit: Limit) {
    super(limit);
  }
}
