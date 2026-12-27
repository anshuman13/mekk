import { afterEach, beforeEach, describe, expect, it, vi } from 'bun:test';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { advanceTimersByTimeAsync } from '../../../../testing.js';
import { claudeSession } from '../../agent/claude/testSession.js';
import { configDir, markLimited, rememberAccount } from '../../agent/claude/accounts.js';
import { STATE_DIR } from '../../config.js';
import { askFolder } from '../../workspace/files.js';
import { GO_ON, GO_ON_MOVED } from './accountWait.js';
import { forgetAccountLines, linesOf } from './accountLines.js';
import type { AgentSession } from '../session.js';

const HOUR = 3_600_000;
const open: AgentSession[] = [];
const login = path.join(configDir('alt') ?? '', '.claude.json');

// A work chat on the Work account, whose agent only records what it is sent.
function chat(session?: string, cwd = '/tmp/project') {
  const s = claudeSession(cwd, session, false, 'alt');
  open.push(s);
  const send = vi.spyOn(s.driver, 'send').mockImplementation(() => undefined);
  vi.spyOn(s.driver, 'start').mockImplementation(() => undefined);
  const handle = (msg: unknown) => (s.driver as unknown as { handle: (m: unknown) => void }).handle(msg);
  const cut = (until: number) => {
    Object.assign(s.driver, { interrupt: async () => undefined });
    s.limit(until);
    handle({ type: 'result', subtype: 'success', uuid: 'cut', result: 'limit', is_error: true });
  };
  // The agent runs, and the next account it is started on ends it before it answers.
  const runs = () =>
    Object.assign(s.driver, {
      q: { close: () => undefined, interrupt: async () => undefined },
      hasRoom: async () => true,
    });
  const ends = () => {
    s.exited();
    (s.driver as unknown as { moveBack: (why: string) => void }).moveBack('the Claude CLI ended');
  };
  const answers = () => handle({ type: 'result', subtype: 'success', uuid: 'answer', result: 'Six.', is_error: false });
  const said = () => s.state.events.flatMap((e) => (e.kind === 'system' ? [e.text] : []));
  return {
    s,
    cut,
    runs,
    ends,
    answers,
    said,
    sent: () => send.mock.calls.map((c) => c[0]),
    on: () => s.state.session.onAccount,
  };
}

beforeEach(() => {
  vi.useFakeTimers();
  mkdirSync(path.dirname(login), { recursive: true });
  writeFileSync(login, JSON.stringify({ oauthAccount: {} }));
  // Work was used before, so it stays the own account when it is signed out.
  rememberAccount('earlier', 'alt');
});
afterEach(() => {
  for (const s of open.splice(0)) s.close();
  for (const a of ['main', 'alt'] as const) markLimited(a, 0);
  rmSync(login, { force: true });
  rmSync(path.join(STATE_DIR, 'claude-signin.json'), { force: true });
  forgetAccountLines(['s-moved', 's-free', 's-lost']);
  vi.useRealTimers();
});

it('goes on at once with the account you choose, and stays there when its own is back', async () => {
  const { s, cut, said, sent, on } = chat();
  s.sendPrompt('raise the prices');
  const until = Date.now() + HOUR;
  cut(until);
  await s.prompt('Leave the bikes');
  expect(on()).toMatchObject({ own: { id: 'alt' }, used: { id: 'alt' }, other: { id: 'main' }, waits: { until } });
  expect(sent()).toEqual(['raise the prices']);
  s.setSession({ sessionId: 's-moved' });
  s.setAccount('main');
  expect(sent().at(-1)).toBe(`${GO_ON_MOVED}\n\nLeave the bikes`);
  expect(said().at(-1)).toMatch(/^From here on /);
  expect(on()).toMatchObject({ own: { id: 'alt' }, used: { id: 'main' } });
  expect(on()).not.toHaveProperty('waits');
  expect(on()).not.toHaveProperty('back');
  await advanceTimersByTimeAsync(2 * HOUR);
  s.move.tell();
  expect(on()?.back).toBe(true);
  expect(s.driver.account).toBe('main');
  // The line stands in the chat after a restart too.
  const { s: again } = chat('s-moved');
  again.replaceHistory({ events: [], context: null, cache: null });
  expect(again.state.events.map((e) => e.kind === 'system' && e.text)).toContain(said().at(-1) as string);
});

it('going back while the own account is still full makes the chat wait', async () => {
  const { s, on, sent } = chat();
  markLimited('alt', Date.now() + HOUR);
  s.setAccount('main');
  s.setAccount('alt');
  expect(on()).toMatchObject({ used: { id: 'alt' }, waits: { why: 'full' } });
  await s.prompt('and the bikes');
  expect(sent()).toEqual([]);
});

it('going back to a signed-out account waits for the sign-in', () => {
  const { s, on } = chat();
  s.setAccount('main');
  rmSync(login);
  s.setAccount('alt');
  expect(on()).toMatchObject({ used: { id: 'alt' }, waits: { why: 'signed_out' } });
});

it('stays where it is and says why when it can’t go back', () => {
  const { s, on } = chat();
  s.setAccount('main');
  const real = s.driver.setAccount.bind(s.driver);
  Object.assign(s.driver, {
    setAccount: () => {
      throw new Error('no login');
    },
  });
  s.setAccount('alt');
  expect(on()).toMatchObject({ used: { id: 'main' }, failed: 'no login' });
  Object.assign(s.driver, { setAccount: real });
  s.setAccount('alt');
  expect(on()).toMatchObject({ used: { id: 'alt' } });
  expect(on()).not.toHaveProperty('failed');
});

it('an account picked while the own one had room is not told to be back', () => {
  const { s, on } = chat();
  s.setSession({ sessionId: 's-free' });
  s.setAccount('main');
  expect(on()).not.toHaveProperty('back');
});

it.each([true, false])('keeps the message when the other account does not start, a turn cut: %p', async (wasCut) => {
  const { s, cut, runs, ends, said, sent, on } = chat('s-lost');
  const until = Date.now() + HOUR;
  if (wasCut) {
    s.sendPrompt('raise the prices');
    cut(until);
  } else markLimited('alt', until);
  await s.prompt('Leave the bikes', 'm1');
  await s.prompt('and the helmets', 'm2');
  const before = sent().length;
  runs();
  await advanceTimersByTimeAsync(1000);
  s.setAccount('main');
  expect(sent()).toHaveLength(before + 1);
  ends();
  expect(on()).toMatchObject({ used: { id: 'alt' }, waits: { why: 'full', until } });
  expect(s.queuedMessages.map((m) => m.id)).toEqual(['m1', 'm2']);
  expect(s.state.events.find((e) => e.id === 'm1')).toMatchObject({ queued: true, removable: true });
  expect(s.state.session.queueHeld).toEqual({ until });
  expect(said().join()).not.toContain('From here on');
  expect(linesOf('s-lost')).toEqual([]);
  await advanceTimersByTimeAsync(HOUR + 61_000);
  expect(sent().slice(before + 1)).toEqual([wasCut ? `${GO_ON}\n\nLeave the bikes` : 'Leave the bikes']);
});

describe('a question to Mordin while both accounts are full', () => {
  const ask = async () => {
    const own = Date.now() + 5 * HOUR;
    const other = Date.now() + HOUR;
    markLimited('alt', own);
    markLimited('main', other);
    const c = chat(undefined, askFolder('work'));
    c.runs();
    await c.s.prompt('Which bikes?', 'm1');
    return { ...c, own, other };
  };

  it('starts at the first reset on the account that has room, and says so under the answer', async () => {
    const { s, on, other, sent, said, answers } = await ask();
    expect(on()).toMatchObject({ used: { id: 'alt' }, bothFull: true, waits: { why: 'full', until: other } });
    await advanceTimersByTimeAsync(HOUR + 61_000);
    expect(s.driver.account).toBe('main');
    expect(sent()).toEqual(['Which bikes?']);
    expect(on()).toMatchObject({ told: true });
    expect(said().join()).not.toContain('From here on');
    answers();
    expect(said().at(-1)).toMatch(/^Answered with Personal, because Work is full until /);
  });

  it('waits for its own account once it has an answer', async () => {
    const { s, on, own, other, sent, answers } = await ask();
    markLimited('alt', 0);
    await advanceTimersByTimeAsync(61_000);
    answers();
    expect([s.driver.account, sent().length]).toEqual(['alt', 1]);
    markLimited('alt', own);
    await s.prompt('And now?');
    expect(on()?.waits?.until).toBe(own);
    expect(on()).not.toHaveProperty('bothFull');
    await advanceTimersByTimeAsync(other - Date.now() + 61_000);
    expect([s.driver.account, sent().length]).toEqual(['alt', 1]);
  });

  it('waits for its own account after the other one did not start', async () => {
    const { s, on, own, sent, ends } = await ask();
    await advanceTimersByTimeAsync(HOUR + 61_000);
    ends();
    expect(on()).toMatchObject({ used: { id: 'alt' }, waits: { until: own } });
    await advanceTimersByTimeAsync(HOUR);
    expect([s.driver.account, sent().length]).toEqual(['alt', 1]);
    expect(s.queuedMessages.map((m) => m.text)).toEqual(['Which bikes?']);
  });
});
