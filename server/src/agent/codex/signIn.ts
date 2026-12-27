import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { readJsonSync } from '../../../../shared/node/json.js';
import type { ProviderLogin, SignInRun, Who } from '../types.js';
import { codexBin, codexHome, codexInstalled, codexSignedIn, codexUsed, forgetCodexLogin } from './binary.js';
import { closeCodexAdmin } from './rpc.js';

const DOCS = 'https://learn.chatgpt.com/docs/auth';
// The first way of the README, which needs neither Homebrew nor npm. It puts the program in ~/.local/bin.
const INSTALL = 'set -o pipefail; curl -fsSL https://chatgpt.com/codex/install.sh | sh';

// Codex keeps the login in auth.json unless its settings name the keychain.
const inFile = (home: string) => {
  const config = path.join(home, 'config.toml');
  const set = existsSync(config) && /^\s*cli_auth_credentials_store\s*=\s*"(\w+)"/m.exec(readFileSync(config, 'utf8'));
  return !set || set[1] === 'file';
};

const claims = (token: string | undefined): { email?: unknown } | null => {
  try {
    return JSON.parse(Buffer.from(token?.split('.')[1] ?? '', 'base64url').toString());
  } catch {
    return null;
  }
};

// The address in the stored login. It goes to the apps only, never to a log.
export function codexWho(home = codexHome()): Who {
  const auth = inFile(home)
    ? readJsonSync<{ tokens?: { id_token?: string } } | null>(path.join(home, 'auth.json'), null)
    : null;
  const email = claims(auth?.tokens?.id_token)?.email;
  return { signedIn: true, ...(typeof email === 'string' && { email }) };
}

// A login in a folder of its own, put in place once it is good: until then the account of before stays signed in. It
// lies in Codex's folder, so the move is a rename.
export function asideIn(home: string) {
  mkdirSync(home, { recursive: true, mode: 0o700 });
  const dir = mkdtempSync(path.join(home, '.mekk-signin-'));
  writeFileSync(path.join(dir, 'config.toml'), 'cli_auth_credentials_store = "file"\n');
  const made = path.join(dir, 'auth.json');
  return {
    env: { CODEX_HOME: dir },
    done: () => {
      chmodSync(made, 0o600);
      renameSync(made, path.join(home, 'auth.json'));
    },
    end: () => rmSync(dir, { recursive: true, force: true }),
  };
}

const changed = () => {
  forgetCodexLogin();
  closeCodexAdmin();
};

const run = (): SignInRun => {
  const home = codexHome();
  return {
    cmd: [codexBin(), 'login', '--device-auth'],
    paste: false,
    done: changed,
    ...(inFile(home) && { aside: () => asideIn(home) }),
    note: 'If the page refuses the code, turn on device code sign-in in the security settings of ChatGPT',
    docs: DOCS,
  };
};

export async function codexLogin(): Promise<ProviderLogin> {
  const isIn = await codexSignedIn();
  const lost = codexUsed() ? 'lost' : 'none';
  return {
    id: 'codex',
    name: 'Codex',
    state: isIn ? 'in' : lost,
    run: run(),
    out: { cmd: [codexBin(), 'logout'], done: changed },
    ...(!codexInstalled() && {
      install: {
        cmd: ['/bin/bash', '-c', INSTALL],
        env: { CODEX_NON_INTERACTIVE: '1' },
        after: () => (codexInstalled() ? run() : null),
      },
    }),
    account: { slot: 'ChatGPT', who: isIn ? codexWho() : null },
  };
}
