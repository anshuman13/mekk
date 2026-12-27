import { afterEach, beforeEach, describe, expect, it, vi } from 'bun:test';
import { rmSync } from 'node:fs';
import path from 'node:path';
import type { Account } from '../../../../shared/protocol.js';
import { clock } from '../../../../shared/util.js';
import { advanceTimersByTimeAsync } from '../../../../testing.js';
import { claudeSession } from '../../agent/claude/testSession.js';
import { markLimited } from '../../agent/claude/accounts.js';
import { noteSignIn } from '../../agent/claude/signIn.js';
import { STATE_DIR } from '../../config.js';
import { GO_ON } from './accountWait.js';
import type { AgentSession } from '../session.js';

const HOUR = 3_600_000;
const open: AgentSession[] = [];

// A chat on the main account whose agent only records what it is sent.
function chat() {
  const s = claudeSession('/tmp/project');
  open.push(s);
  const interrupt = vi.fn(async (): Promise<void> => undefined);
  Object.assign(s.driver, { q: { interrupt, close: () => undefined } });
  const send = vi.spyOn(s.driver, 'send').mockImplementation(() => undefined);
  Object.assign(s.driver, { hasRoom: async () => true });
  const handle = (msg: unknown) => (s.driver as unknown as { handle: (m: unknown) => void }).handle(msg);
  const ends = (uuid = 'r1') => handle({ type: 'result', subtype: 'success', uuid, result: 'done', is_error: false });
  const cut = (until: number) => {
    s.limit(until);
    handle({ type: 'result', subtype: 'success', uuid: 'cut', result: 'limit', is_error: true });
  };
  const said = () => s.state.events.flatMap((e) => (e.kind === 'system' ? [e.text] : []));
  return { s, send, sent: () => send.mock.calls.map((c) => c[0]), handle, ends, cut, said };
}

beforeEach(() => {
  vi.useFakeTimers();
  markLimited('main', 0);
  rmSync(path.join(STATE_DIR, 'claude-signin.json'), { force: true });
});
afterEach(() => {
  for (const s of open.splice(0)) s.close();
  markLimited('main', 0);
  vi.useRealTimers();
});

describe('a chat whose account is full', () => {
  it('goes on at the reset with the message that waits, once, and says so', async () => {
    const { s, sent, cut, said, ends } = chat();
    const until = Date.now() + HOUR;
    s.sendPrompt('raise the prices');
    cut(until);
    await s.prompt('Leave the bikes', 'm1');
    expect(sent()).toEqual(['raise the prices']);
    expect(s.queuedMessages).toEqual([{ id: 'm1', text: 'Leave the bikes' }]);
    await advanceTimersByTimeAsync(HOUR + 61_000);
    expect(sent()).toEqual(['raise the prices', `${GO_ON}\n\nLeave the bikes`]);
    expect(said()).toContain(`Went on at ${clock(until)}`);
    expect(s.state.events.at(-1)).toMatchObject({ kind: 'user', id: 'm1', text: 'Leave the bikes', queued: false });
    ends();
    await advanceTimersByTimeAsync(2 * HOUR);
    expect(sent()).toHaveLength(2);
    expect(s.wait.now).toBeNull();
  });

  it('sends nothing while it is still full, and takes the new time', async () => {
    const { s, sent, cut, said } = chat();
    s.sendPrompt('raise the prices');
    cut(Date.now() + HOUR);
    const later = Date.now() + 6 * HOUR;
    const hasRoom = async (a: Account) => {
      markLimited(a, later);
      return false;
    };
    Object.assign(s.driver, { hasRoom });
    await advanceTimersByTimeAsync(HOUR + 61_000);
    expect(sent()).toHaveLength(1);
    expect(said()).toEqual([]);
    expect(s.wait.now).toEqual({ why: 'full', until: later, cut: true });
  });

  it('lets a message wait at once when the account is known to be full, and goes on early when it has room', async () => {
    const { s, sent } = chat();
    markLimited('main', Date.now() + HOUR);
    await s.prompt('hello', 'm1');
    await s.steer('and this', 'm2');
    expect(sent()).toEqual([]);
    expect(s.state.session.running).toBe(false);
    markLimited('main', 0);
    await advanceTimersByTimeAsync(61_000);
    expect(sent()).toEqual(['hello']);
  });

  it('does not go on after Stop', async () => {
    const { s, sent, handle } = chat();
    s.sendPrompt('raise the prices');
    await s.queueNext('later', 'm1');
    const before = sent().length;
    void s.stop();
    s.limit(Date.now() + HOUR);
    handle({ type: 'result', subtype: 'error_during_execution', uuid: 'r1', errors: [], is_error: true });
    await advanceTimersByTimeAsync(2 * HOUR);
    expect(sent()).toHaveLength(before);
  });

  it('only loses the wait when nothing was cut and nothing waits', async () => {
    const { s, sent, said } = chat();
    s.limit(Date.now() + HOUR);
    expect(s.wait.now).toMatchObject({ cut: false });
    await advanceTimersByTimeAsync(HOUR + 61_000);
    expect(s.wait.now).toBeNull();
    expect([sent(), said()]).toEqual([[], []]);
  });
});

it('a chat whose account is signed out opens without its agent and goes on after the sign-in', async () => {
  const { s, sent, handle } = chat();
  const refusal = {
    type: 'assistant',
    parent_tool_use_id: null,
    error: 'authentication_failed',
    message: { content: [{ type: 'text', text: 'Please run /login' }], usage: {} },
  };
  s.sendPrompt('raise the prices');
  noteSignIn('main', refusal);
  handle(refusal);
  handle({ type: 'result', subtype: 'success', uuid: 'r1', result: 'Please run /login', is_error: true });
  expect(s.wait.now).toEqual({ why: 'signed_out', until: null, cut: true });
  expect(s.failed).toBe(false);
  const start = vi.spyOn(s.driver, 'start');
  s.start();
  await s.prompt('Leave the bikes');
  await advanceTimersByTimeAsync(HOUR);
  expect([start.mock.calls.length, sent().length]).toEqual([0, 1]);
  rmSync(path.join(STATE_DIR, 'claude-signin.json'));
  await advanceTimersByTimeAsync(61_000);
  expect(sent().at(-1)).toBe(`${GO_ON}\n\nLeave the bikes`);
});
