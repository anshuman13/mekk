// The pull requests of all projects in one list, with what needs you first.
import { existsSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import type { PullGroup, PullList, PullRequest, PullRow } from '../../../../shared/protocol.js';
import { DAY, HOUR, MIN } from '../../../../shared/time.js';
import { listAll } from '../../agent/allChats.js';
import { profileOf } from '../../settings.js';
import { tellHub } from '../assistant.js';
import { closedPrs, listPrs, repoKey } from '../github.js';

const MOST_DONE = 10;
const RECENT = 30 * DAY;
// How long a list is good, so that GitHub is not asked often. One that you change here is forgotten at once.
const OPEN_FOR = 5 * MIN;
const RECENT_FOR = HOUR;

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

// The projects of your latest sessions, also when none of them is open.
export async function recentFolders() {
  const recent = (await listAll()).filter((s) => Date.now() - s.lastModified < RECENT).flatMap((s) => s.cwd ?? []);
  return [...new Set(recent)].filter((dir) => existsSync(path.join(dir, '.git')));
}

// open: the folders of the open sessions, whose errors are told. One that is only recent is left out when it fails.
// What Mordin needs to see that a question and a pull request are about the same thing (assistant/src/sense/).
const STANDS: Partial<Record<PullGroup, string>> = {
  ready: 'mine, can be merged now',
  waiting: 'mine, waits for others or is a draft',
  stopped: 'mine, stopped',
  review: 'somebody asks for my review',
};
function forMordin(p: PullRow) {
  const stands = STANDS[p.group];
  if (!stands) return [];
  const why = p.why ? `: ${p.why}` : '';
  return [{ url: p.url, title: p.title, project: p.project, stands: `${stands}${why}`, profile: profileOf(p.dir) }];
}

export async function allPulls(open: string[], recent: string[], fresh: boolean): Promise<PullList> {
  const errors: string[] = [];
  const told = new Set(open.map(repoKey));
  const read = projectsOf([...open, ...recent]).map(async (project) => {
    const isOpen = told.has(repoKey(project.dir));
    const how = [fresh && isOpen, isOpen ? OPEN_FOR : RECENT_FOR] as const;
    try {
      const [prs, done] = await Promise.all([listPrs(project.dir, ...how), closedPrs(project.dir, ...how)]);
      const row = (p: PullRequest): PullRow => ({ ...p, dir: project.dir, project: project.name, ...groupOf(p) });
      return { project, rows: [...prs, ...done].map(row) };
    } catch (err) {
      // A folder that is not on GitHub has none.
      if (noRemote(err) || !isOpen) return null;
      errors.push((err as Error).message);
      return { project, rows: [] };
    }
  });
  const got = (await Promise.all(read)).filter((r) => r !== null);
  const rows = got.flatMap((r) => r.rows).sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
  const done = rows.filter((r) => r.group === 'done').slice(0, MOST_DONE);
  const byName = (a: { name: string }, b: { name: string }) => a.name.localeCompare(b.name);
  void tellHub('/pulls', { mac: os.hostname(), pulls: rows.flatMap(forMordin) });
  return {
    pulls: [...rows.filter((r) => r.group !== 'done'), ...done],
    projects: got.map((r) => r.project).sort(byName),
    ...(errors[0] && { error: errors[0] }),
  };
}
