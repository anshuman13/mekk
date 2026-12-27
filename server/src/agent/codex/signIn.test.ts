import { mkdtempSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, expect, it } from 'bun:test';
import { cancelSignIn, signInView, startSignIn } from '../signIn.js';
import type { SignInRun } from '../types.js';
import { asideIn, codexWho } from './signIn.js';

const token = (email: string) => `a.${Buffer.from(JSON.stringify({ email })).toString('base64url')}.c`;
const auth = (email: string) => JSON.stringify({ tokens: { id_token: token(email) } });
const PAGE = 'echo "https://auth.test/device "; echo "ABCD-12345"';

const signIn = async (home: string, script: string) => {
  const run: SignInRun = {
    cmd: ['/bin/sh', '-c', script],
    paste: false,
    done: () => undefined,
    aside: () => asideIn(home),
  };
  await startSignIn({ id: 'codex', name: 'Codex', state: 'in', run });
  await Bun.sleep(100);
  return signInView('codex')?.state;
};

afterEach(() => cancelSignIn('codex'));

it('keeps the account of before until another one is signed in', async () => {
  const home = mkdtempSync(path.join(os.tmpdir(), 'codex-'));
  const file = path.join(home, 'auth.json');
  writeFileSync(file, auth('sam@old.example'));

  expect(await signIn(home, `${PAGE}; echo half > $CODEX_HOME/auth.json; exit 1`)).toBe('failed');
  expect(codexWho(home).email).toBe('sam@old.example');

  const made = auth('sam@new.example');
  expect(await signIn(home, `${PAGE}; echo '${made}' > $CODEX_HOME/auth.json`)).toBe('done');
  expect(readFileSync(file, 'utf8').trim()).toBe(made);
  expect(codexWho(home).email).toBe('sam@new.example');
  expect(readdirSync(home)).toEqual(['auth.json']);
});
