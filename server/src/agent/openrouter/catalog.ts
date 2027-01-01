import { passingFailure } from '../passing.js';
import { SendError } from '../loop/types.js';
import { z } from 'zod';
import { EFFORT_LEVELS } from '../../../../shared/protocol.js';
import type { RouterCatalog, RouterChoice, RouterModel } from '../../../../shared/workspace/openrouter.js';

export const modelId = z
  .string()
  .max(200)
  .regex(/^[\w~.-]+\/[\w.-]+(?::[\w.-]+)*$/);
const tokens = z.number().int().positive().nullish().catch(null);
const row = z.object({
  id: modelId,
  context_length: z.number().int().positive().nullish(),
  supported_parameters: z.array(z.string()).nullish(),
  pricing: z.record(z.string(), z.unknown()).nullish(),
  top_provider: z.object({ max_completion_tokens: tokens, context_length: tokens }).nullish().catch(null),
  reasoning: z
    .object({ supported_efforts: z.array(z.string()).nullish(), default_effort: z.string().nullish() })
    .nullish()
    .catch(null),
});
const freeId = (id: string) => id === 'openrouter/free' || id.endsWith(':free');

function effortOf(reasoning: z.infer<typeof row>['reasoning']): Pick<RouterModel, 'efforts' | 'defaultEffort'> {
  const efforts = EFFORT_LEVELS.filter((level) => reasoning?.supported_efforts?.includes(level));
  if (efforts.length < 2) return {};
  const defaultEffort = efforts.find((level) => level === reasoning?.default_effort);
  return { efforts, ...(defaultEffort && { defaultEffort }) };
}

function model(found: z.infer<typeof row>): RouterModel {
  const { id, context_length, supported_parameters, pricing, top_provider } = found;
  const rooms = [context_length, top_provider?.context_length].filter((n) => n != null);
  const { overrides, ...base } = pricing ?? {};
  const rates = Object.values(base);
  const known = base.prompt && base.completion && rates.every((v) => typeof v === 'string' && /^\d+(\.\d+)?$/.test(v));
  const zero = known && rates.every((v) => typeof v === 'string' && /^0+(\.0+)?$/.test(v));
  const billing = freeId(id)
    ? zero && overrides === undefined
      ? 'free'
      : 'unknown'
    : known && !zero
      ? 'paid'
      : 'unknown';
  return {
    id,
    billing,
    context: rooms.length ? Math.min(...rooms) : null,
    tools: supported_parameters?.includes('tools') ?? false,
    ...(top_provider?.max_completion_tokens && { maxReply: top_provider.max_completion_tokens }),
    ...effortOf(found.reasoning),
    pricing: pricing ?? {},
  };
}

let cache: RouterCatalog = { fetchedAt: null, stale: true, models: [] };
export async function catalog(refresh = false, signal?: AbortSignal): Promise<RouterCatalog> {
  if (!refresh && !cache.stale && cache.fetchedAt && Date.now() - cache.fetchedAt < 300_000) return cache;
  try {
    const timeout = AbortSignal.timeout(10000);
    const response = await fetch('https://openrouter.ai/api/v1/models', {
      redirect: 'error',
      signal: signal ? AbortSignal.any([signal, timeout]) : timeout,
    });
    if (!response.ok) throw new Error();
    const { data } = z.object({ data: z.array(z.unknown()).min(1) }).parse(await response.json());
    const models = data.flatMap((value) => {
      const parsed = row.safeParse(value);
      return parsed.success ? [model(parsed.data)] : [];
    });
    if (!models.length || new Set(models.map((m) => m.id)).size !== models.length) throw new Error();
    cache = { fetchedAt: Date.now(), stale: false, models };
  } catch {
    cache = { ...cache, stale: true };
  }
  return cache;
}

export function resolveModel(choice: RouterChoice | null, snapshot: RouterCatalog): RouterModel {
  if (!choice || !modelId.safeParse(choice.id).success) throw new Error('Select an OpenRouter model');
  if (snapshot.stale || !snapshot.fetchedAt || Date.now() - snapshot.fetchedAt >= 300_000)
    throw new SendError('OpenRouter catalog unavailable.', { retry: true, passing: passingFailure(null) });
  const found = snapshot.models.find((m) => m.id === choice.id);
  if (choice.billing === 'manual' && !freeId(choice.id) && (!found || found.billing === 'unknown')) {
    return { id: choice.id, billing: 'unknown', tools: false, context: found?.context ?? null, pricing: {} };
  }
  if (!found || found.billing === 'unknown' || choice.billing !== found.billing)
    throw new Error('Model unavailable or billing changed');
  return found;
}
