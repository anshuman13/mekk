import { z } from 'zod';
import { SendError } from '../loop/types.js';
import { passingFailure } from '../passing.js';
import { withoutKey } from './settings.js';

const NO_CREDIT = 'OpenRouter has no credit left. Add some and try again.';
const TOO_LONG = 'This chat is too long for the model. Use /clear to start fresh, or pick a model with more room.';
const DETAIL = 300;

const body = z.object({
  code: z.union([z.number(), z.string()]).nullish(),
  message: z.string().nullish(),
  metadata: z.object({ raw: z.unknown().optional() }).nullish().catch(null),
});

export const tooLong = () => new SendError(TOO_LONG);
export const lostConnection = () =>
  new SendError('Lost the connection to OpenRouter.', { retry: true, passing: passingFailure(null) });

// What OpenRouter or the model's provider says, on one short line.
function detailOf({ message, metadata }: z.infer<typeof body>) {
  const raw = typeof metadata?.raw === 'string' ? metadata.raw : '';
  const text = raw && (!message || message === 'Provider returned error') ? raw : (message ?? '');
  return withoutKey(text).replace(/\s+/g, ' ').trim().slice(0, DETAIL);
}

// An `error` of OpenRouter as the error of a request. wait: what Retry-After asked for, in ms.
export function refusal(status: number | null, error: unknown, wait?: number): SendError {
  const parsed = body.safeParse(error);
  const found = parsed.success ? parsed.data : {};
  const code = status ?? (Number(found.code) || 500);
  const detail = detailOf(found);
  if (/context_length_exceeded|maximum context length/i.test(`${found.code} ${detail}`)) return tooLong();
  if (code === 401) return new SendError('OpenRouter refused the key. Check it in Settings > Accounts.');
  // With Retry-After it is a short hold on spending, and the account is not empty.
  if (code === 402 && wait === undefined) return new SendError(NO_CREDIT);
  const passing = passingFailure(code === 408 ? null : code);
  const about = detail && ` (${detail})`;
  if (passing || code === 402)
    return new SendError(`OpenRouter: ${passing ?? 'spending is on hold'}${about}.`, { retry: true, wait, passing });
  return new SendError(`OpenRouter refused the request${about || ` (${code})`}.`);
}

function retryAfter(value: string | null): number | undefined {
  if (!value) return undefined;
  const ms = /^\d+(\.\d+)?$/.test(value.trim()) ? Number(value) * 1000 : Date.parse(value) - Date.now();
  return Number.isFinite(ms) ? Math.max(0, ms) : undefined;
}

export async function refusedResponse(response: Response): Promise<SendError> {
  const text = await response.text().catch(() => '');
  let error: unknown;
  try {
    error = JSON.parse(text).error;
  } catch {
    error = undefined;
  }
  return refusal(response.status, error, retryAfter(response.headers.get('retry-after')));
}
