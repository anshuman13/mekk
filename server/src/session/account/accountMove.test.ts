import { afterEach, beforeEach, expect, it, vi } from 'bun:test';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { advanceTimersByTimeAsync } from '../../../../testing.js';
import { claudeSession } from '../../agent/claude/testSession.js';
import { configDir, markLimited, rememberAccount } from '../../agent/claude/accounts.js';
import { STATE_DIR } from '../../config.js';
import { GO_ON_MOVED } from './accountWait.js';
import { forgetAccountLines } from './accountLines.js';
import type { AgentSession } from '../session.js';

const HOUR = 3_600_000;
const open: AgentSession[] = [];
const login = path.join(configDir('alt') ?? '', '.claude.json');

// A work chat on the Work account, whose agent only records what it is sent.
function chat(session?: string) {
  const s = claudeSession('/tmp/project', session, false, 'alt');
  open.push(s);
  const send = vi.spyOn(s.driver, 'send').mockImplementation(() => undefined);
  vi.spyOn(s.driver, 'start').mockImplementation(() => undefined);
  const handle = (msg: unknown) => (s.driver as unknown as { handle: (m: unknown) => void }).handle(msg);
  const cut = (until: number) => {
    Object.assign(s.driver, { interrupt: async () => undefined });
    s.limit(until);
    handle({ type: 'result', subtype: 'success', uuid: 'cut', result: 'limit', is_error: true });
  };
  const said = () => s.state.events.flatMap((e) => (e.kind === 'system' ? [e.text] : []));
  return { s, cut, said, sent: () => send.mock.calls.map((c) => c[0]), on: () => s.state.session.onAccount };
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
  forgetAccountLines(['s-moved', 's-free']);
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
