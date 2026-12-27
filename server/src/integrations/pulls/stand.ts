// What keeps a pull request from being merged, the first thing first.
import type { PullRequestDetail, PullStand } from '../../../../shared/protocol.js';

const step = (is: PullStand['step'], title: string, text = ''): PullStand => ({ step: is, title, text });

export function standOf(d: PullRequestDetail, decision = ''): PullStand {
  const base = d.base || 'the main branch';
  if (d.state === 'MERGED') return step('merged', `Merged into ${base}`);
  if (d.state === 'CLOSED') return step('closed', 'Closed without a merge');
  if (d.conflicts) return step('conflicts', `Conflicts with ${base}`);
  const failed = d.checks.filter((c) => c.state === 'failure');
  if (failed.length === 1) return step('checks', `${failed[0].name} failed`);
  if (failed.length) return step('checks', `${failed.length} of ${d.checks.length} checks failed`);
  if (d.draft) return step('draft', 'This is a draft');
  if (d.checks.some((c) => c.state === 'pending')) return step('running', 'Checks are running');
  const against = (d.people ?? []).filter((p) => p.state === 'changes');
  if (against.length || decision === 'CHANGES_REQUESTED') return step('review', 'Changes requested');
  if (decision === 'REVIEW_REQUIRED') return step('review', 'Somebody has to approve it first');
  return step('ready', 'Ready to merge');
}
