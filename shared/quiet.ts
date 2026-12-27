import { z } from 'zod';

// Quiet nights: from `from` to `to` nothing rings or shows, on any device. One setting for all of them, and the newest
// `at` wins. ring: a chat that needs you or fails rings all the same. shared/fixtures/quiet-nights.json holds the cases,
// and the phone runs the same ones.

const hour = z.number().int().min(0).max(23);
export const quietHours = z.object({ on: z.boolean(), from: hour, to: hour, ring: z.boolean() });
export const quietShape = quietHours.extend({ at: z.number().int().nonnegative() });
export type Quiet = z.output<typeof quietShape>;

export const DEFAULT_QUIET: Quiet = { on: true, from: 22, to: 7, ring: false, at: 0 };

export type Span = { from: number; to: number };

// The last night that has begun, also when it goes on. Null when the nights are off.
export function lastNight(q: Quiet, now: number): Span | null {
  if (!q.on || q.from === q.to) return null;
  const begin = new Date(now);
  begin.setHours(q.from, 0, 0, 0);
  if (begin.getTime() > now) {
    begin.setDate(begin.getDate() - 1);
    begin.setHours(q.from, 0, 0, 0);
  }
  const end = new Date(begin);
  if (q.to < q.from) end.setDate(end.getDate() + 1);
  end.setHours(q.to, 0, 0, 0);
  return { from: begin.getTime(), to: end.getTime() };
}

export function atNight(q: Quiet, now: number) {
  const night = lastNight(q, now);
  return !!night && now < night.to;
}

// Whether a notification may show now. chat: it is about a chat.
export const showsNow = (q: Quiet, kind: string, chat: boolean, now: number) =>
  !atNight(q, now) || (q.ring && chat && (kind === 'needs' || kind === 'failed'));
