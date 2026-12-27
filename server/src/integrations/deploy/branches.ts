// The branches that can go to a place: those of this clone, newest first, or a search through all on GitHub.
import type { DeployBranch } from '../../../../shared/protocol.js';
import { git } from '../../workspace/git.js';
import { defaultBranch } from '../github.js';
import { graphql } from './gh.js';
import { titleOf } from './page.js';

const SHOWN = 5;
const FOUND = 20;
const COMMIT = /^[0-9a-f]{7,40}$/i;

async function newest(cwd: string): Promise<DeployBranch[]> {
  const format = '%(refname:lstrip=3)%09%(committerdate:iso-strict)%09%(authoremail:trim)';
  const [out, mine, main] = await Promise.all([
    git(cwd, ['for-each-ref', 'refs/remotes/origin', '--sort=-committerdate', `--format=${format}`]),
    git(cwd, ['config', 'user.email']).catch(() => ''),
    defaultBranch(cwd),
  ]);
  const rows = out
    .split('\n')
    .map((l) => l.split('\t'))
    .filter(([name]) => name && name !== 'HEAD');
  const others = rows.filter(([name]) => name !== main);
  const own = (r: string[]) => r[2] === mine.trim();
  const first = [...others.filter(own), ...others.filter((r) => !own(r))].slice(0, SHOWN);
  return [...first, ...rows.filter(([name]) => name === main)].map(([name, at]) => ({ ref: name, title: name, at }));
}

type Commit = { oid?: string; messageHeadline?: string; committedDate?: string };
const QUERY = `query($owner: String!, $name: String!, $q: String!) {
  repository(owner: $owner, name: $name) {
    refs(refPrefix: "refs/heads/", query: $q, first: 100) { nodes { name target { ... on Commit { committedDate } } } }
    object(expression: $q) { ... on Commit { oid messageHeadline committedDate } }
  }
}`;

async function search(cwd: string, repo: string, q: string): Promise<DeployBranch[]> {
  const [owner, name] = repo.split('/');
  const { repository } = await graphql<{
    repository: { refs: { nodes: { name: string; target: Commit | null }[] } | null; object: Commit | null };
  }>(cwd, QUERY, { owner, name, q });
  const found = (repository.refs?.nodes ?? []).map((b) => ({
    ref: b.name,
    title: b.name,
    at: b.target?.committedDate ?? '',
  }));
  found.sort((a, b) => Number(b.ref === q) - Number(a.ref === q) || b.at.localeCompare(a.at));
  const c = COMMIT.test(q) && !found.some((b) => b.ref === q) ? repository.object : null;
  const pasted = c?.oid ? [{ ref: c.oid, title: titleOf(c.messageHeadline ?? ''), at: c.committedDate ?? '' }] : [];
  return [...pasted, ...found].slice(0, FOUND);
}

export const branches = async (cwd: string, repo: string, q: string) => ({
  branches: await (q ? search(cwd, repo, q) : newest(cwd)),
});
