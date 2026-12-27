// The steps of one deploy, from its statuses on GitHub. The deploy service writes each step as "type:step
// step:smoke-tests state:in_progress", between plain "type:deploy" ones.
import type { DeployStep } from '../../../../shared/protocol.js';
import { api } from './gh.js';

const HOUR = 60 * 60_000;
const MOST_KEPT = 100;
const STEP = /\bstep:(\S+)\s+state:(\S+)/;
const FINAL = ['success', 'failure', 'error', 'inactive'];
const FAILED = ['failure', 'error'];

type Status = { state: string; description: string | null; created_at: string };
type Named = Omit<DeployStep, 'state'> & { state: 'done' | 'running' | 'failed' };

export const isFailed = (state: string) => FAILED.includes(state);
// The service stops a deploy when a newer one came, which is no failure.
export const isCanceled = (d: { state: string; description: string | null }) =>
  isFailed(d.state) && /\bcancell?ed:/i.test(d.description ?? '');
// Nothing is on its way an hour after its last word.
export const isGoing = (d: { state: string; changed: string }, now = Date.now()) =>
  !FINAL.includes(d.state) && !(now - Date.parse(d.changed) > HOUR);
export const isSilent = (d: { state: string; changed: string }, now = Date.now()) =>
  !FINAL.includes(d.state) && now - Date.parse(d.changed) > HOUR;

// Newest first.
export async function statusesOf(cwd: string, repo: string, id: number): Promise<Status[]> {
  const got: unknown = JSON.parse(await api(cwd, [`repos/${repo}/deployments/${id}/statuses?per_page=100`]));
  if (!Array.isArray(got)) throw new Error('GitHub returned an unexpected deployment status');
  return got;
}

const nameOf = (step: string) => {
  const name = step.replace(/[-_]+/g, ' ');
  return name.charAt(0).toUpperCase() + name.slice(1);
};

function stepsOf(statuses: Status[]): Named[] {
  const steps = new Map<string, Named['state']>();
  for (const s of [...statuses].reverse()) {
    const [, name, state] = STEP.exec(s.description ?? '') ?? [];
    if (name) steps.set(nameOf(name), state === 'success' ? 'done' : isFailed(state) ? 'failed' : 'running');
  }
  return [...steps].map(([name, state]) => ({ name, state }));
}

type Line = { at: string; text: string };
const MOST_LINES = 8;
const SAID: Record<string, string> = { done: 'done', failed: 'failed', running: 'started' };

// What the service said last, oldest first: each step as it went, and its own words.
function linesOf(statuses: Status[]): Line[] {
  const lines = [...statuses].reverse().flatMap((s): Line[] => {
    const [own] = stepsOf([s]);
    const why = reasonOf(s.description ?? '');
    const step = own && `${own.name} ${SAID[own.state]}`;
    const text = [step, why].filter(Boolean).join(': ');
    return text ? [{ at: s.created_at, text }] : [];
  });
  return lines.slice(-MOST_LINES);
}

type Ended = { steps: Named[]; lines: Line[] };
const ended = new Map<string, Ended>();

async function endedSteps(cwd: string, repo: string, id: number): Promise<Ended> {
  const key = `${repo} ${id}`;
  const kept = ended.get(key);
  if (kept) return kept;
  const statuses = await statusesOf(cwd, repo, id);
  const end = { steps: stepsOf(statuses), lines: linesOf(statuses) };
  if (ended.size >= MOST_KEPT) ended.clear();
  ended.set(key, end);
  return end;
}

// The steps of the one that runs, then those the last deploy that worked had and this one has not started.
export async function runningSteps(cwd: string, repo: string, id: number, worked?: number): Promise<DeployStep[]> {
  const [own, before] = await Promise.all([
    statusesOf(cwd, repo, id).then(stepsOf),
    worked === undefined ? [] : endedSteps(cwd, repo, worked).then((e) => e.steps),
  ]);
  return [
    ...own.map((s) => ({ name: s.name, state: s.state === 'done' ? ('done' as const) : ('running' as const) })),
    ...before.filter((b) => !own.some((s) => s.name === b.name)).map((b) => ({ name: b.name, state: 'todo' as const })),
  ];
}

function stoppedAt(steps: Named[]) {
  const last = [...steps].reverse();
  return (last.find((s) => s.state === 'failed') ?? last.find((s) => s.state === 'running'))?.name ?? '';
}

export async function failedSteps(cwd: string, repo: string, id: number) {
  const { steps, lines } = await endedSteps(cwd, repo, id);
  return { step: stoppedAt(steps), lines };
}

// What the service said besides its own marks.
export const reasonOf = (description: string) =>
  description
    .replace(/\b(?:type|step|state):\S+/g, '')
    .replace(/\s+/g, ' ')
    .trim();

// How a deploy ended, or null while it goes on. One success is enough, also when a newer deploy made it inactive.
export function endOf(statuses: Status[], since: number, now = Date.now()) {
  if (statuses.some((s) => s.state === 'success')) return { how: 'out' as const, step: '' };
  const last = statuses.find((s) => FINAL.includes(s.state));
  if (last && (last.state === 'inactive' || isCanceled(last))) return { how: 'replaced' as const, step: '' };
  if (last) return { how: 'failed' as const, step: stoppedAt(stepsOf(statuses)) };
  const heard = statuses.length ? Date.parse(statuses[0].created_at) : since;
  return now - Math.max(heard, since) > HOUR ? { how: 'silent' as const, step: '' } : null;
}
