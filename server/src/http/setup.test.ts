import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, beforeEach, describe, expect, it } from 'bun:test';
import type { ScanHealth } from '../../../shared/hub/types.js';
import { rememberAccount } from '../agent/claude/accounts.js';
import { claudeLogins, noteSignIn, signInState } from '../agent/claude/signIn.js';
import { claudeSession } from '../agent/claude/testSession.js';
import { unstubAllEnvs } from '../../../testing.js';
import { STATE_DIR } from '../config.js';
import { setupRows, type Setup } from './setup.js';

const login = (dir: string) => {
  mkdirSync(dir, { recursive: true });
  writeFileSync(path.join(dir, '.claude.json'), JSON.stringify({ oauthAccount: {} }));
};
const MAIN = process.env.CLAUDE_CONFIG_DIR ?? '';
const refusal = { type: 'assistant', error: 'authentication_failed', message: { content: [] } };
const good = { type: 'result', subtype: 'success', is_error: false, usage: { output_tokens: 5 } };

const allOk = (over: Partial<Setup> = {}): Setup => ({
  logins: [
    { id: 'claude:main', name: 'The Personal Claude account', state: 'in', run: null },
    { id: 'codex', name: 'Codex', state: 'none', run: null },
  ],
  folder: { found: true, root: '/tmp/work' },
  hub: { state: 'ok', here: true, scans: [{ scan: 'slack', ok: 5 }], paused: [] },
  phone: true,
  ...over,
});
const faulty = (over: Partial<Setup> = {}) => setupRows(allOk(over)).filter((r) => r.state !== 'ok');
const scans = (list: ScanHealth[], paused: string[] = []) =>
  faulty({ hub: { state: 'ok', here: true, scans: list, paused } });

afterAll(unstubAllEnvs);

describe('Claude sign-in', () => {
  beforeEach(() => {
    rmSync(path.join(STATE_DIR, 'claude-signin.json'), { force: true });
    login(MAIN);
    login(process.env.AGENTVIEW_ALT_CLAUDE ?? '');
  });

  it('is lost after a refused turn and back after the next good one, for that account only', () => {
    expect([signInState('main'), signInState('alt'), signInState('alt2')]).toEqual(['in', 'in', 'none']);
    noteSignIn('alt', refusal);
    // The turn a refusal ends also reads success, and a command the CLI answers itself has no output tokens.
    noteSignIn('alt', { ...good, is_error: true });
    noteSignIn('alt', { ...good, usage: { output_tokens: 0 } });
    noteSignIn('main', good);
    expect([signInState('main'), signInState('alt')]).toEqual(['in', 'lost']);
    noteSignIn('alt', good);
    expect(signInState('alt')).toBe('in');
  });

  it('is back at once after signing in again', async () => {
    noteSignIn('alt', refusal);
    noteSignIn('alt2', refusal);
    (await claudeLogins()).find((l) => l.id === 'claude:alt')?.run?.done();
    expect([signInState('alt'), signInState('alt2')]).toEqual(['in', 'lost']);
  });

  it('a login that is gone is lost only when chats have used the account', () => {
    rmSync(path.join(MAIN, '.claude.json'));
    expect(signInState('main')).toBe('none');
    rememberAccount('s1', 'main');
    expect(signInState('main')).toBe('lost');
  });

  it('counts for the account the process ran on, also after the chat moved to another', async () => {
    const s = claudeSession('/tmp/project', undefined, false, 'alt');
    const driver = s.driver as unknown as { account: string; q: unknown; consume: () => Promise<void> };
    driver.q = (async function* () {
      driver.account = 'main';
      yield refusal;
    })();
    await driver.consume();
    expect([signInState('main'), signInState('alt')]).toEqual(['in', 'lost']);
  });
});

describe('setup rows', () => {
  it('leaves out a scan error that holds a secret', () => {
    const [row] = scans([{ scan: 'gmail', failed: 2, error: 'GET https://ola:hunter22@mail.example failed' }]);
    expect(row.text).toBe('The Gmail scan failed');
  });
});
