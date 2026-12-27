import { exec, type ExecError } from '../../../../shared/node/exec.js';
import type { GitRun } from '../../../../shared/protocol.js';

const KEEP = 200;
const TAIL = 4096;
// Writes have their own list, so status polls and graph pages never push a failed push off it.
const reads = new Map<string, GitRun[]>();
const writes = new Map<string, GitRun[]>();
let nextId = 1;
export const newRunId = () => nextId++;
// Running writes by run id, so Stop can kill a push held by a slow hook.
const stoppers = new Map<number, AbortController>();

const tail = (s = '') => (s.length > TAIL ? s.slice(-TAIL) : s);

export function gitOutput(cwd: string) {
  return { runs: [...(reads.get(cwd) ?? []), ...(writes.get(cwd) ?? [])].sort((a, b) => b.id - a.id) };
}

export const writing = (cwd: string) => (writes.get(cwd) ?? []).some((r) => r.running);

export function stopGit(cwd: string, id: number) {
  const run = writes.get(cwd)?.find((r) => r.id === id);
  const stopper = stoppers.get(id);
  if (!run?.running || !stopper) throw new Error('That git command is not running');
  stopper.abort();
  return { ok: true };
}

// Long enough for a signing prompt or a slow hook, short enough that a request never hangs for good.
const LIMIT_MS = 300_000;

// For a command somebody follows: its own time limit, its id for `stopGit`, and what it prints.
export interface Follow {
  limit?: number;
  started?: (id: number) => void;
  output?: (text: string) => void;
}

function track(cwd: string, args: string[], write: boolean, follow?: Follow) {
  const run: GitRun = { id: newRunId(), args, at: Date.now(), running: true, ...(write && { write: true as const }) };
  const runs = write ? writes : reads;
  const list = runs.get(cwd) ?? [];
  list.push(run);
  if (list.length > KEEP) list.splice(0, list.length - KEEP);
  runs.set(cwd, list);
  const stopper = new AbortController();
  if (write) stoppers.set(run.id, stopper);
  follow?.started?.(run.id);
  const output = (stream: 'stdout' | 'stderr', text: string) => {
    run[stream] = tail((run[stream] ?? '') + text);
    follow?.output?.(text);
  };
  const done = (code: number | null, stdout?: string, stderr?: string) => {
    stoppers.delete(run.id);
    delete run.running;
    const why = stopper.signal.aborted ? `${stderr ?? ''}\nstopped` : stderr;
    Object.assign(run, { ms: Date.now() - run.at, code, stdout: tail(stdout), stderr: tail(why) });
  };
  // Only writes stream their output and can be stopped.
  const live = write ? { onOutput: output, signal: stopper.signal } : {};
  return { done, live, stopped: () => stopper.signal.aborted };
}

// For a command that takes file names: without it git reads `[id].ts` as a pattern that also fits `i.ts`.
export const LITERAL = { GIT_LITERAL_PATHSPECS: '1' };

// The tree of a repository without a commit.
export const EMPTY_TREE = '4b825dc642cb6eb9a060e54bf8d69288fbee4904';

export const git = async (cwd: string, args: string[], ok = [0], env?: Record<string, string>, input?: string) =>
  (await run(cwd, args, ok, env, input, false)).stdout;

export const writeGit = (cwd: string, args: string[], env?: Record<string, string>, input?: string, follow?: Follow) =>
  run(cwd, args, [0], env, input, true, follow);

async function run(
  cwd: string,
  args: string[],
  ok: number[],
  env: Record<string, string> | undefined,
  input: string | undefined,
  write: boolean,
  follow?: Follow,
) {
  const { done, live, stopped } = track(cwd, args, write, follow);
  const limit = follow?.limit ?? LIMIT_MS;
  try {
    const r = await exec('git', args, {
      cwd,
      input,
      ...live,
      maxBuffer: 64 * 1024 * 1024,
      timeout: limit,
      // biome-ignore lint/style/noProcessEnv: git inherits the server's environment
      ...(env && { env: { ...process.env, ...env } }),
    });
    done(0, r.stdout, r.stderr);
    return { stdout: r.stdout, stderr: r.stderr };
  } catch (err) {
    const e = err as ExecError;
    const code = typeof e.code === 'number' ? e.code : null;
    done(code, e.stdout, e.stderr || e.message);
    if (!stopped() && code !== null && ok.includes(code)) return { stdout: e.stdout ?? '', stderr: e.stderr ?? '' };
    throw failure(e, args, stopped(), limit);
  }
}

function failure(e: ExecError, args: string[], stopped: boolean, limit: number) {
  if (stopped) return new Error(`git ${args[0]} was stopped`);
  if (e.code === 'ENOENT') return new Error('git is not installed');
  if (e.killed) return new Error(`git ${args[0]} timed out after ${limit / 1000}s`);
  // What a pre-push hook prints goes to stdout, and git's own line does not say why.
  const hook = args[0] === 'push' ? (e.stdout?.trim() ?? '') : '';
  return new Error([hook, e.stderr?.trim() || e.message].filter(Boolean).join('\n'));
}
