// The pull requests of all projects in one list, with what needs you first.
import path from 'node:path';
import type { PullGroup, PullList, PullRequest, PullRow } from '../../../../shared/protocol.js';
import { closedPrs, listPrs, repoKey } from '../github.js';

const MOST_DONE = 10;

// Where it stands, and why it stopped.
export function groupOf(p: PullRequest): { group: PullGroup; why?: string } {
  if (p.state) return { group: 'done' };
  if (!p.mine) return { group: p.reviewRequested ? 'review' : 'others' };
  if (p.conflicts) return { group: 'stopped', why: 'Conflicts' };
  if (p.checks === 'failure') return { group: 'stopped', why: 'Checks failed' };
  if (p.review === 'CHANGES_REQUESTED') return { group: 'stopped', why: 'Changes requested' };
  const waits = p.draft || p.checks === 'pending' || p.review === 'REVIEW_REQUIRED';
  return { group: waits ? 'waiting' : 'ready' };
}

const noRemote = (err: unknown) => /no GitHub remote/i.test((err as Error).message);

// One folder for each project: the chats of one repository and its worktrees share it.
export function projectsOf(cwds: string[]) {
  const dirs = new Map<string, string>();
  for (const cwd of cwds) if (!dirs.has(repoKey(cwd))) dirs.set(repoKey(cwd), cwd);
  return [...dirs].map(([key, dir]) => ({ dir, name: path.basename(key) }));
}

export async function allPulls(cwds: string[], fresh: boolean): Promise<PullList> {
  const errors: string[] = [];
  const read = projectsOf(cwds).map(async (project) => {
    try {
      const [open, done] = await Promise.all([listPrs(project.dir, fresh), closedPrs(project.dir, fresh)]);
      const row = (p: PullRequest): PullRow => ({ ...p, dir: project.dir, project: project.name, ...groupOf(p) });
      return { project, rows: [...open, ...done].map(row) };
    } catch (err) {
      // A folder that is not on GitHub has none.
      if (noRemote(err)) return null;
      errors.push((err as Error).message);
      return { project, rows: [] };
    }
  });
  const got = (await Promise.all(read)).filter((r) => r !== null);
  const rows = got.flatMap((r) => r.rows).sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
  const done = rows.filter((r) => r.group === 'done').slice(0, MOST_DONE);
  const byName = (a: { name: string }, b: { name: string }) => a.name.localeCompare(b.name);
  return {
    pulls: [...rows.filter((r) => r.group !== 'done'), ...done],
    projects: got.map((r) => r.project).sort(byName),
    ...(errors[0] && { error: errors[0] }),
  };
}
