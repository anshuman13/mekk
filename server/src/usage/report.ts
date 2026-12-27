import {
  ACCOUNT_NAME,
  type Account,
  type Provider,
  type UsageAccount,
  type UsageReport,
  type UsageWindow,
} from '../../../shared/protocol.js';
import { burnRate, helperAdvice } from '../../../shared/build/build.js';
import { limitLabel } from '../../../shared/workspace/providers.js';
import { provider, providerIds, providerOf } from '../agent/registry.js';
import { latestSample, localDays, samplesSince, tokensByDay, type UsageKey } from './store.js';

import { WEEK } from '../../../shared/time.js';

export const usageKeys = async () =>
  (
    await Promise.all(
      providerIds().map((p) =>
        provider(p)
          .usage.keys()
          .catch(() => [] as UsageKey[]),
      ),
    )
  ).flat();

export async function usageReport(
  days = 30,
  now = Date.now(),
  keys: Promise<UsageKey[]> = usageKeys(),
): Promise<UsageReport> {
  const { list, since } = localDays(days, now);
  return {
    accounts: (await keys)
      .filter((k): k is UsageAccount['account'] => k !== 'openrouter')
      .map((account) => {
        const byDay = new Map(tokensByDay(account, since).map((d) => [d.day, d]));
        return {
          account,
          name: account === 'codex' ? 'Codex' : ACCOUNT_NAME[account],
          latest: latestSample(account),
          series: samplesSince(account, now - WEEK),
          days: list.map((day) => byDay.get(day) ?? { day, input: 0, output: 0, cacheWrite: 0, cacheRead: 0 }),
        };
      }),
  };
}

// When a full account has room again, by the refusal it got and by its last sample. Null when it has room.
export function fullUntilOf(account: Account | 'codex', now = Date.now()) {
  const u = latestSample(account);
  const full = [u?.fiveHour, u?.week].filter((w) => w && w.pct >= 100).map((w) => w?.resetsAt ?? 0);
  const until = Math.max(account === 'codex' ? 0 : (provider('claude').usage.limitedUntil?.(account) ?? 0), ...full);
  return until > now ? until : null;
}

// What is left of the next 5 hours and the week, in percent. A window that has reset since the last sample is unknown.
export function leftOf(account: Account | 'codex', now = Date.now()) {
  const u = latestSample(account);
  const left = (w?: UsageWindow) =>
    w && (w.resetsAt ?? Infinity) > now ? Math.max(0, 100 - Math.round(w.pct)) : undefined;
  const [hours, week] = [left(u?.fiveHour), left(u?.week)];
  return hours === undefined && week === undefined ? undefined : { hours, week };
}

export function usageKey(o: { chat?: string; provider?: Provider }): UsageKey | undefined {
  return provider(o.chat ? providerOf(o.chat) : (o.provider ?? 'claude')).usage.chatKey(o.chat);
}

export function helperReport(
  agents: number,
  key: UsageKey | undefined = provider('claude').usage.chatKey(),
  now = Date.now(),
) {
  if (key === 'openrouter') return { helpers: 0, why: 'no helper agents on this provider' };
  const latest = key ? latestSample(key) : null;
  const label = key === 'codex' ? limitLabel('codex') : key ? limitLabel('claude', key) : undefined;
  if (!key || !latest?.fiveHour) return { helpers: 0, why: `no ${label ? `${label} ` : ''}5-hour usage known` };
  const rate = burnRate(samplesSince(key, now - 15 * 60_000));
  return helperAdvice(
    {
      pct: latest.fiveHour.pct,
      resetsAt: latest.fiveHour.resetsAt,
      rate,
      weekPct: latest.week?.pct ?? null,
      agents,
      label,
    },
    now,
  );
}
