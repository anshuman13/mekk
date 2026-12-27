import type { SignIn } from '../../../shared/workspace/setup.js';
import { eachChunk, exec } from '../../../shared/node/exec.js';
import { errText } from '../../../shared/util.js';
import type { ProviderLogin, SignInRun } from './types.js';

type Attempt = {
  view: SignIn;
  proc: Bun.Subprocess<'pipe', 'pipe', 'pipe'> | null;
  code?: string;
  // Settles once the link is there or the login has ended.
  ready: Promise<void>;
  ended: Promise<void>;
};

// What the clients read when a sign-in is done.
type Told = () => Promise<Partial<SignIn>>;

const LINK_MS = 20_000;
const CODE_MS = 45_000;
// Codex's own code expires after 15 minutes.
const OPEN_MS = 15 * 60_000;

const attempts = new Map<string, Attempt>();

const within = (p: Promise<void>, ms: number) => {
  let timer: NodeJS.Timeout | undefined;
  return Promise.race([p, new Promise<void>((r) => (timer = setTimeout(r, ms)))]).finally(() => clearTimeout(timer));
};

// The link the CLI prints and, for a login that takes no code back, the code to type on that page. Both count only once
// the text after them has arrived, so a link cut in two by the pipe is not used.
export function readPrompt(output: string, paste: boolean): Pick<SignIn, 'url' | 'userCode'> | null {
  const text = Bun.stripANSI(output);
  const url = /https:\/\/\S+(?=\s)/.exec(text)?.[0];
  if (!url) return null;
  if (paste) return { url };
  const userCode = /(?:^|\s)([A-Z0-9]{4,}-[A-Z0-9]{4,})\s*\n/m.exec(text)?.[1];
  return userCode ? { url, userCode } : null;
}

const lastLine = (output: string) =>
  Bun.stripANSI(output)
    .split('\n')
    .map((l) => l.trim())
    .filter((l) => l && !l.includes('https://'))
    .at(-1);

type Ended = { output: string; linked: boolean; slow: boolean; code?: string };

// The sentence, the button that starts over, and the CLI's own line without the code that was sent.
export function failureOf({ output, linked, slow, code }: Ended): Partial<SignIn> {
  const line = lastLine(output);
  const detail = line && !(code && line.includes(code)) ? { detail: line } : {};
  if (slow) return { error: 'The sign-in page was open too long', again: 'Retry', ...detail };
  if (!linked) return { error: 'The sign-in page did not come', again: 'Retry', ...detail };
  if (code && /code/i.test(line ?? ''))
    return { error: 'That code is wrong or too old', again: 'Get a new code', ...detail };
  return { error: 'Signing in did not work', again: 'Retry', ...detail };
}

const spawn = (cmd: string[], env?: Record<string, string | undefined>) =>
  Bun.spawn(cmd, {
    // The app opens the link, so the CLI must not open a browser on this Mac.
    // biome-ignore lint/style/noProcessEnv: the CLI inherits the server's environment
    env: { ...process.env, ...env, BROWSER: '/usr/bin/true' },
    stdin: 'pipe',
    stdout: 'pipe',
    stderr: 'pipe',
    timeout: OPEN_MS,
  });

// Everything the command printed, once it has ended.
async function follow(proc: NonNullable<Attempt['proc']>, on?: (stdout: string, stderr: string) => void) {
  let output = '';
  let errors = '';
  await Promise.all([
    eachChunk(proc.stdout, (s) => {
      output += s;
      on?.(output, errors);
    }),
    eachChunk(proc.stderr, (s) => {
      errors += s;
      on?.(output, errors);
    }),
    proc.exited,
  ]);
  return `${output}\n${errors}`;
}

async function login(a: Attempt, run: SignInRun, linked: () => void, told?: Told) {
  const { view } = a;
  const { cmd, paste, note, docs } = run;
  const aside = run.aside?.();
  try {
    const proc = spawn(cmd, { ...run.env, ...aside?.env });
    a.proc = proc;
    Object.assign(view, { state: 'waiting', paste, note, docs });
    const output = await follow(proc, (out, err) => {
      const found = view.url ? null : (readPrompt(out, paste) ?? readPrompt(err, paste));
      if (!found) return;
      Object.assign(view, found);
      linked();
    });
    if (proc.exitCode !== 0) {
      const slow = proc.signalCode !== null;
      Object.assign(view, { state: 'failed', ...failureOf({ output, linked: !!view.url, slow, code: a.code }) });
      return;
    }
    aside?.done();
    run.done();
    Object.assign(view, await told?.(), { state: 'done' });
  } finally {
    aside?.end();
  }
}

async function install(a: Attempt, how: NonNullable<ProviderLogin['install']>) {
  const proc = spawn(how.cmd, how.env);
  a.proc = proc;
  proc.stdin.end();
  const output = await follow(proc);
  const run = proc.exitCode === 0 ? how.after() : null;
  if (!run)
    Object.assign(a.view, {
      state: 'failed',
      error: 'Installing did not work',
      again: 'Retry',
      detail: lastLine(output),
    });
  return run;
}

function open({ id, run, account, install: how }: ProviderLogin, told?: Told): Attempt {
  const { slot, who } = account ?? {};
  const view: SignIn = {
    id,
    state: how ? 'installing' : 'waiting',
    paste: !!run?.paste,
    ...(slot && { slot }),
    ...(who?.signedIn && who.email && { expects: who.email }),
    ...(run?.docs && { docs: run.docs }),
  };
  const link = Promise.withResolvers<void>();
  const never = Promise.resolve();
  const a: Attempt = { view, proc: null, ready: never, ended: never };
  attempts.set(id, a);
  const go = async () => {
    const next = how ? await install(a, how) : run;
    // It can be cancelled while it installs.
    if (next && attempts.get(id) === a) await login(a, next, link.resolve, told);
  };
  a.ended = go().catch((err) => {
    Object.assign(view, { state: 'failed', error: 'Signing in did not work', again: 'Retry', detail: errText(err) });
  });
  a.ready = Promise.race([link.promise, a.ended]);
  return a;
}

export const signInView = (id: string) => attempts.get(id)?.view ?? null;

type Options = { linkMs?: number; install?: boolean; told?: Told };

// Starts the CLI's own login and answers once its link is known. One that still waits is used again. An install takes
// longer than a request may, so it is answered at once.
export async function startSignIn(to: ProviderLogin, o: Options = {}): Promise<SignIn> {
  const { id, name, run } = to;
  if (!run) throw new Error(`${id} has no sign-in`);
  let a = attempts.get(id);
  if (a?.view.state !== 'waiting' && a?.view.state !== 'installing') {
    if (to.install && !o.install) {
      const error = `${name} is not installed on this Mac`;
      return { id, state: 'missing', paste: run.paste, error, again: `Install ${name}`, docs: run.docs };
    }
    a = open(to, o.told);
  }
  if (a.view.state === 'installing') return a.view;
  await within(a.ready, o.linkMs ?? LINK_MS);
  if (a.view.state === 'waiting' && !a.view.url) {
    cancelSignIn(id);
    return { ...a.view, state: 'failed', ...failureOf({ output: '', linked: false, slow: false }) };
  }
  return a.view;
}

// Null when no sign-in waits for a code. The code is a credential: it goes to the CLI only, never to a log. A code that
// gets no answer ends the sign-in, so the next one has a new page.
export async function sendSignInCode(id: string, code: string, codeMs = CODE_MS): Promise<SignIn | null> {
  const a = attempts.get(id);
  if (a?.view.state !== 'waiting' || !a.view.paste || !a.proc) return null;
  a.code = code;
  a.proc.stdin.write(`${code}\n`);
  await a.proc.stdin.flush();
  await within(a.ended, codeMs);
  if ((a.view.state as SignIn['state']) !== 'waiting') return a.view;
  cancelSignIn(id);
  return { ...a.view, state: 'failed', error: 'The code got no answer', again: 'Get a new code' };
}

export function cancelSignIn(id: string) {
  const a = attempts.get(id);
  attempts.delete(id);
  a?.proc?.kill();
}

export async function signOut({ id, out }: ProviderLogin) {
  if (!out) throw new Error(`${id} has no sign-out`);
  cancelSignIn(id);
  // biome-ignore lint/style/noProcessEnv: the CLI inherits the server's environment
  await exec(out.cmd[0], out.cmd.slice(1), { env: { ...process.env, ...out.env }, timeout: 20_000 });
  out.done();
}

// The Claude CLI goes on waiting when its input closes.
process.on('exit', () => {
  for (const id of [...attempts.keys()]) cancelSignIn(id);
});
