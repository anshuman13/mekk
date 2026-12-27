import { describe, expect, it } from 'bun:test';
import { nextStep } from './briefs.js';

describe('nextStep', () => {
  const base = {
    pausing: false,
    asked: false,
    failed: false,
    auto: false,
    open: 2,
    until: null,
    more: false,
    idle: 0,
    weekPct: 10,
    now: 1000,
  };
  it('takes the next task while tasks are open', () => expect(nextStep(base).kind).toBe('task'));
  it('pauses for you on a blocked task unless auto', () => {
    expect(nextStep({ ...base, asked: true })).toEqual({ kind: 'pause', why: 'Needs you: a task is blocked' });
    expect(nextStep({ ...base, asked: true, auto: true }).kind).toBe('task');
  });
  it('pauses when you asked, before anything else', () =>
    expect(nextStep({ ...base, pausing: true, asked: true })).toMatchObject({ why: 'Paused by you' }));
  it('finds more work until the stop time, then recaps', () => {
    expect(nextStep({ ...base, open: 0, until: 5000, more: true }).kind).toBe('more');
    expect(nextStep({ ...base, open: 0, until: 5000 }).kind).toBe('recap');
    expect(nextStep({ ...base, open: 0, until: 5000, more: true, idle: 2 }).kind).toBe('recap');
    expect(nextStep({ ...base, until: 500 })).toEqual({ kind: 'recap', why: expect.stringContaining('reached') });
    expect(nextStep({ ...base, open: 0 })).toEqual({ kind: 'recap', why: 'all tasks done' });
  });
  it('recaps at the weekly cap', () => expect(nextStep({ ...base, weekPct: 95 }).kind).toBe('recap'));
});
