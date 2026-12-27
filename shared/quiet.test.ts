import { afterAll, expect } from 'bun:test';
import cases from './fixtures/quiet-nights.json' with { type: 'json' };
import { atNight, DEFAULT_QUIET, lastNight } from './quiet.js';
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
