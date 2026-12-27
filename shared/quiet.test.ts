import { afterAll, expect, it } from 'bun:test';
import cases from './fixtures/quiet-nights.json' with { type: 'json' };
import { atNight, DEFAULT_QUIET, lastMorning, lastNight, showsNow } from './quiet.js';
import { each } from './testEach.js';

const zone = process.env.TZ;
process.env.TZ = 'Europe/Oslo';
afterAll(() => {
  if (zone === undefined) delete process.env.TZ;
  else process.env.TZ = zone;
});

const iso = (t: number) => new Date(t).toISOString();

each('knows the night', cases, (c) => {
  process.env.TZ = 'Europe/Oslo';
  const [from, to] = c.quiet;
  const q = { ...DEFAULT_QUIET, on: !c.off, from, to };
  const now = Date.parse(c.now);
  expect(atNight(q, now)).toBe(c.night);
  const last = lastNight(q, now);
  expect(last && [iso(last.from), iso(last.to)]).toEqual(c.last?.map((t: string) => iso(Date.parse(t))) ?? null);
});

it('knows the last morning, from the evening before', () => {
  const at = (day: number, h: number) => new Date(2027, 0, day, h).getTime();
  const last = (from: number, to: number, now: number, on = true) =>
    Object.values(lastMorning({ ...DEFAULT_QUIET, on, from, to }, now));
  expect(last(22, 7, at(14, 7))).toEqual([at(13, 17), at(14, 7)]);
  expect(last(22, 7, at(14, 3))).toEqual([at(12, 17), at(13, 7)]);
  expect(last(16, 7, at(14, 12))).toEqual([at(13, 16), at(14, 7)]);
  expect(last(1, 9, at(14, 12))).toEqual([at(13, 17), at(14, 9)]);
  expect(last(22, 7, at(14, 8), false)).toEqual([at(13, 17), at(14, 8)]);
});

it('does not show by day what happened in the night', () => {
  const at = (h: number, m = 0) => new Date(2027, 0, 14, h, m).getTime();
  const shows = (now: number, when: number, ring = false) =>
    showsNow({ ...DEFAULT_QUIET, ring }, 'failed', true, now, when);
  expect([shows(at(7), at(6, 59)), shows(at(7), at(7)), shows(at(3), at(3))]).toEqual([false, true, false]);
  expect(shows(at(3), at(3), true)).toBe(true);
});
