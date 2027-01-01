import { setTimeout as sleep } from 'node:timers/promises';
import type { Limits } from './limits.js';
import { sizeOf, tokensIn } from './size.js';
import type { Spent } from './spent.js';
import { LimitReached, type Loop, type Reply, SendError, type SendRequest } from './types.js';

type Request = Pick<Loop, 'send' | 'messages' | 'signal' | 'limits' | 'onWait' | 'extra'> &
  Pick<SendRequest, 'tools' | 'onText' | 'onReasoning'> & {
    spent: Spent;
    // The answer so far is lost, and nothing of it may stay.
    onDrop(): void;
  };

// "8 seconds", "5 minutes" or "3 hours".
export const span = (ms: number) => {
  const seconds = Math.ceil(ms / 1000);
  if (seconds < 60) return seconds === 1 ? '1 second' : `${seconds} seconds`;
  const minutes = Math.ceil(ms / 60_000);
  if (minutes > 120) return `${Math.ceil(minutes / 60)} hours`;
  return minutes === 1 ? '1 minute' : `${minutes} minutes`;
};

// One try. It ends at once on a stop, and when nothing came for too long, also when `send` ignores its signal.
function once(o: Request, onPart: (bytes: number) => void): Promise<Reply> {
  const quiet = new AbortController();
  return new Promise((resolve, reject) => {
    let over = false;
    let timer: ReturnType<typeof setTimeout>;
    const end = (settle: () => void) => {
      if (over) return;
      over = true;
      clearTimeout(timer);
      o.signal.removeEventListener('abort', stop);
      settle();
      quiet.abort();
    };
    const stop = () => end(() => reject(o.signal.reason));
    const listen = () => {
      clearTimeout(timer);
      const text = `The model sent nothing for ${span(o.limits.silence)}, so the turn ended. Write Continue to go on.`;
      timer = setTimeout(() => end(() => reject(new SendError(text))), o.limits.silence);
    };
    const live =
      <T>(take: (value: T) => void) =>
      (value: T) => {
        if (!over) take(value);
      };
    if (o.signal.aborted) return reject(o.signal.reason);
    o.signal.addEventListener('abort', stop, { once: true });
    listen();
    o.send({
      messages: o.messages,
      tools: o.tools,
      signal: quiet.signal,
      onText: live(o.onText),
      onReasoning: live(o.onReasoning),
      onPart: live((bytes) => {
        listen();
        onPart(bytes);
      }),
    }).then(
      (reply) => end(() => resolve(reply)),
      (error) => end(() => reject(error)),
    );
  });
}

// How long to wait before the next try. It throws the error when there is none.
function waitFor(error: unknown, tries: number, limits: Limits): number {
  if (!(error instanceof SendError) || !error.retry) throw error;
  const asked = error.wait ?? 0;
  if (asked > limits.longestAsked) throw new SendError(`${error.message} Try again in ${span(asked)}.`);
  if (tries >= limits.tries) throw error;
  return Math.max(asked, Math.min(limits.firstWait * 2 ** tries, limits.longestWait));
}

// An unfinished answer can be billed too, and mostly nobody says for how much.
function countLost(o: Request, error: unknown, bytes: number | null) {
  if (error instanceof SendError && error.usage) o.spent.add(error.usage);
  else if (bytes !== null) o.spent.add({ input: sizeOf(o.messages, o.extra), output: tokensIn(bytes), cost: null });
}

// One request with its tries, the only place that asks again.
export async function request(o: Request): Promise<Reply> {
  for (let tries = 0; ; tries++) {
    let bytes: number | null = null;
    try {
      const reply = await once(o, (more) => {
        bytes = (bytes ?? 0) + more;
      });
      o.spent.add(reply.usage);
      return reply;
    } catch (error) {
      countLost(o, error, bytes);
      if (o.signal.aborted) throw error;
      o.onDrop();
      const ms = waitFor(error, tries, o.limits);
      const over = o.spent.over();
      if (over) throw new LimitReached(over);
      o.onWait({ why: (error as Error).message, ms });
      try {
        await sleep(ms, undefined, { signal: o.signal });
      } finally {
        // Also on a stop, or the next turn would show this wait.
        o.onWait(null);
      }
    }
  }
}
