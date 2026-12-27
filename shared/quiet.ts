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

// Mordin's own reminders stay away from this hour.
export const EVENING = 17;
// When the morning begins while the nights are off.
const MORNING = 8;

const atHour = (day: Date, hour: number) => new Date(day).setHours(hour, 0, 0, 0);

// The last morning that has come. Its message is about what happened between the two: from 17:00 the day before, or
// when the night began if that was earlier, until the night ended.
export function lastMorning(q: Quiet, now: number): Span {
  const nights = q.on && q.from !== q.to;
  const day = new Date(now);
  const hour = nights ? q.to : MORNING;
  if (atHour(day, hour) > now) day.setDate(day.getDate() - 1);
  const to = atHour(day, hour);
  day.setDate(day.getDate() - 1);
  const evening = atHour(day, EVENING);
  return { from: nights ? Math.min(evening, lastNight(q, to)?.from ?? evening) : evening, to };
}

// Whether a notification may show now. chat: it is about a chat. at: when it happened. What happened in the night is in
// the message of the morning, so it does not come alone after it either.
export function showsNow(q: Quiet, kind: string, chat: boolean, now: number, at = now) {
  if (q.ring && chat && (kind === 'needs' || kind === 'failed')) return true;
  const night = lastNight(q, now);
  return !night || (now >= night.to && !(at >= night.from && at < night.to));
}
