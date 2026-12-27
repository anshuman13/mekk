import type { GitPush, GitPushState } from '../../../../shared/protocol.js';
import { goesLive } from '../../integrations/deploy/deploy.js';
import { defaultBranch, prsVersion, pullOfBranch, signedOut } from '../../integrations/github.js';
import { pullMerge, push } from './actions.js';
import { exists } from './actionArgs.js';
import { type Follow, git, newRunId, stopGit } from './gitExec.js';
import { guardedGit } from './guard.js';
import { type FromChat, pullText } from './pullRequest.js';
import { clearOriginTags } from './refs.js';

// A push may wait for all checks of a project. Stop is there for one that hangs.
const PUSH_LIMIT_MS = 30 * 60_000;
const GITHUB_MS = 10_000;
const LOOK_MS = 30_000;
const TAIL_LINES = 40;
const TAIL_CHARS = 16_000;

interface Job {
  push: GitPush;
  ready: Promise<unknown>;
  // The git command that runs now, for Stop.
  run?: number;
  stopped?: boolean;
  said: string;
  chat: FromChat;
  // The last time GitHub was asked what comes next. `wait`: something changed here, so its answer is waited for.
  look?: { at: number; version: string; done: Promise<void>; wait: boolean };
}
const jobs = new Map<string, Job>();

const OFFLINE = [
  /^ssh: (Could not resolve hostname|connect to host)/m,
  /^fatal: unable to access .*(Could not resolve|Failed to connect|Couldn't connect|Connection|timed out|SSL_ERROR|returned error: 5\d\d)/m,
  /^(kex_exchange_identification|ssh_dispatch_run_fatal|Connection (closed|reset|timed out))\b/m,
];
const LOST = /remote end hung up unexpectedly|unexpected disconnect/;
const SIGN_IN = /: Permission denied \(|^fatal: Authentication failed|^fatal: could not read (Username|Password)/m;
const NO_PUSH = /^error: failed to push some refs/;

// What stopped a push, from git's own text. A pre-push hook can print anything, also a push that failed in a test. So
// only what stands right above git's last "failed to push some refs" counts. Without that line no hook has run, as
// git asks the remote first.
export function pushState(text: string): GitPushState {
  const lines = text.split('\n');
  const end = lines.map((l) => NO_PUSH.test(l)).lastIndexOf(true);
  if (end < 0) {
    if (SIGN_IN.test(text)) return 'signin';
    return OFFLINE.some((re) => re.test(text)) || LOST.test(text) ? 'offline' : 'refused';
  }
  const above = lines.slice(0, end);
  const refs = above.slice(above.map((l) => /^ [ !*+=-] /.test(l)).lastIndexOf(false) + 1).join('\n');
  if (/^ ! \[rejected\].*\((fetch first|non-fast-forward)\)/m.test(refs)) return 'behind';
  if (/^ ! \[/m.test(refs)) return 'refused';
  const last = above.slice(-3).join('\n');
  if (LOST.test(last)) return 'offline';
  return /^error: (src refspec|The destination you provided)/m.test(above.join('\n')) ? 'refused' : 'check';
}

// biome-ignore lint/suspicious/noControlCharactersInRegex: the colours a check prints
const COLOURS = /\x1b\[[0-9;?]*[A-Za-z]/g;
const linesOf = (text: string) =>
  text
    .replace(COLOURS, '')
    .split(/\r\n|\n|\r/)
    .map((l) => l.trimEnd());

const textLines = (text: string) => linesOf(text).filter(Boolean);

function tailOf(text: string, state: GitPushState) {
  const lines = linesOf(text).filter((l) => state !== 'check' || !NO_PUSH.test(l));
  return lines.join('\n').trim().split('\n').slice(-TAIL_LINES).join('\n');
}

const trimmed = (p: Promise<string>) => p.then((s) => s.trim());
const headOf = (cwd: string) => trimmed(git(cwd, ['rev-parse', '--verify', '-q', 'HEAD'], [0, 1]));
export const unpushedCount = async (cwd: string) =>
  Number(await git(cwd, ['rev-list', '--count', 'HEAD', '--not', '--remotes'], [0, 128])) || 0;

// The branch the push goes to, as last fetched. A branch without an upstream can still have its name on origin.
async function theirBranch(cwd: string, branch: string) {
  const upstream = await trimmed(git(cwd, ['rev-parse', '--abbrev-ref', '@{u}'], [0, 128]));
  if (upstream) return { ref: upstream, tracked: true };
  return (await exists(cwd, `refs/remotes/origin/${branch}`)) ? { ref: `origin/${branch}`, tracked: false } : undefined;
}

// Whose commits are in the way, seen from `from`.
async function others(cwd: string, branch: string, from: string): Promise<Pick<GitPush, 'by' | 'theirs'>> {
  const their = await theirBranch(cwd, branch);
  if (!their) return {};
  const names = (await git(cwd, ['log', '--format=%an', `${from}..${their.ref}`])).split('\n').filter(Boolean);
  const by = new Set(names).size === 1 ? names[0].split(' ')[0] : '';
  return { theirs: names.length, ...(by && { by }) };
}

type Leads = Pick<GitPush, 'leads' | 'pr' | 'merged' | 'base'>;

const isGitHub = async (cwd: string) =>
  /github/i.test(await git(cwd, ['config', '--get', 'remote.origin.url'], [0, 1]).catch(() => ''));

const afterMain = async (cwd: string, base: string): Promise<Leads> => ({
  leads: (await goesLive(cwd)) ? 'live' : 'chat',
  base,
});

// Undefined when GitHub does not say it.
async function askGitHub(cwd: string, branch: string, head: string): Promise<Leads | undefined> {
  const base = await defaultBranch(cwd);
  if (!branch) return { leads: 'chat', base };
  if (branch === base) return afterMain(cwd, base);
  try {
    const pull = await pullOfBranch(cwd, branch, head);
    if (!pull) return { leads: 'open-pr', base };
    if (!pull.merged) return { leads: 'pr', pr: pull.number, base };
    const after = pull.base === base ? await afterMain(cwd, base) : { leads: 'chat' as const, base: pull.base };
    return { ...after, pr: pull.number, merged: true };
  } catch (err) {
    return signedOut(err) && (await isGitHub(cwd)) ? { leads: 'signin', base } : undefined;
  }
}

async function look(cwd: string, job: Job) {
  const { push: p } = job;
  const late = Bun.sleep(GITHUB_MS).then(() => undefined);
  const mine = job.look;
  const found = await Promise.race([askGitHub(cwd, p.branch, p.head).catch(() => undefined), late]);
  // A later look knows more.
  if (!found || job.look !== mine) return;
  delete p.pr;
  delete p.merged;
  Object.assign(p, found);
  if (p.leads === 'open-pr')
    pullText(cwd, job.chat).catch(() => {
      // The form asks for it again.
    });
}

function startLook(cwd: string, job: Job, wait: boolean) {
  const now = { at: Date.now(), version: prsVersion(cwd), done: Promise.resolve(), wait };
  job.look = now;
  now.done = look(cwd, job);
  return now.done;
}

// A pull request can be opened or merged on github.com or by the chat, so GitHub is asked again while the page is open.
async function lookAgain(cwd: string, job: Job) {
  const { push: p, look: last } = job;
  if (!p.branch || p.branch === p.base || p.merged) return;
  if (last?.version !== prsVersion(cwd)) void startLook(cwd, job, true);
  else if (Date.now() - last.at > LOOK_MS) void startLook(cwd, job, false);
  if (job.look?.wait) await job.look.done;
}

// Merges what others pushed. False when the push cannot go on: the page then says which files clash.
async function pullFirst(cwd: string, job: Job) {
  const { push: p } = job;
  const their = await theirBranch(cwd, p.branch);
  if (their && !their.tracked) await guardedGit(cwd, ['branch', `--set-upstream-to=${their.ref}`]);
  const before = p.head;
  try {
    const pulled = (await pullMerge(cwd, { autostash: true })) as { clash?: string; kept?: string };
    p.head = await headOf(cwd);
    if (pulled.clash === undefined) return true;
    Object.assign(p, { tail: pulled.clash, ...(pulled.kept && { kept: pulled.kept }) });
  } catch (err) {
    if (!/stopped on conflicts$/.test(String(err))) throw err;
  } finally {
    clearOriginTags(cwd);
  }
  Object.assign(p, await others(cwd, p.branch, before));
  p.state = 'conflict';
  return false;
}

async function failed(cwd: string, job: Job, err: unknown) {
  const { push: p } = job;
  if (job.stopped) {
    p.state = 'stopped';
    return;
  }
  const text = (err as Error).message;
  const state = pushState(text);
  p.tail = tailOf(state === 'check' ? job.said || text : text, state);
  if (state === 'behind') {
    await git(cwd, ['fetch', '--all'], [0], { GIT_TERMINAL_PROMPT: '0' }).catch(() => '');
    clearOriginTags(cwd);
    Object.assign(p, await others(cwd, p.branch, p.head).catch(() => ({})));
  }
  p.state = state;
}

async function carry(cwd: string, job: Job, pull: boolean) {
  const { push: p } = job;
  const follow: Follow = {
    limit: PUSH_LIMIT_MS,
    started: (id) => {
      job.run = id;
    },
    output: (text) => {
      job.said = (job.said + text).slice(-TAIL_CHARS);
      p.line = textLines(job.said).at(-1) ?? p.line;
    },
  };
  try {
    if (pull && !(await pullFirst(cwd, job))) return;
    if (job.stopped) throw new Error('stopped');
    await push(cwd, follow);
    p.leads = 'chat';
    await startLook(cwd, job, false);
    p.state = 'done';
  } catch (err) {
    await failed(cwd, job, err);
  } finally {
    delete p.line;
  }
}

// Starts the push and answers at once; `pushNow` says how it goes. A second start joins the one that runs.
export async function startPush(cwd: string, pull: boolean, chat: FromChat): Promise<GitPush> {
  const now = jobs.get(cwd);
  if (now?.push.state === 'running') {
    await now.ready;
    return now.push;
  }
  const p: GitPush = { id: newRunId(), state: 'running', commits: 0, branch: '', head: '' };
  const job: Job = { push: p, ready: Promise.resolve(), said: '', chat };
  const fill = async () => {
    [p.commits, p.branch, p.head] = await Promise.all([
      unpushedCount(cwd),
      trimmed(git(cwd, ['branch', '--show-current'])),
      headOf(cwd),
    ]);
  };
  job.ready = fill();
  jobs.set(cwd, job);
  try {
    await job.ready;
  } catch (err) {
    jobs.delete(cwd);
    throw err;
  }
  void carry(cwd, job, pull);
  return p;
}

export function stopPush(cwd: string, id: number) {
  const job = jobs.get(cwd);
  if (job?.push.id !== id) return undefined;
  if (job.push.state !== 'running') throw new Error('That push is not running');
  job.stopped = true;
  // Between two commands there is nothing to stop, and the next one does not start.
  if (job.run !== undefined)
    try {
      stopGit(cwd, job.run);
    } catch {
      // It ended just now.
    }
  return { ok: true };
}

// How the push of the folder goes, without a run of git.
export const pushNow = (cwd: string) => ({ push: jobs.get(cwd)?.push ?? null });

// The last push, as long as it says something about how the folder is now.
export async function lastPush(cwd: string, unpushed: number, stopped: boolean): Promise<GitPush | undefined> {
  const job = jobs.get(cwd);
  const p = job?.push;
  if (!p || p.state === 'running') return p;
  if (p.state === 'conflict') return stopped || (await git(cwd, ['ls-files', '-u'])).trim() ? p : undefined;
  if (p.head !== (await headOf(cwd))) return undefined;
  if (p.state === 'done') await lookAgain(cwd, job);
  return p.state === 'done' || unpushed ? p : undefined;
}
