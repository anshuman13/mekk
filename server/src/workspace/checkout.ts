import { exec } from '../../../shared/node/exec.js';

// The main checkout of the repo the chat is in, also when the chat runs inside one of its worktrees.
// Cached for a minute: build records, cards and the board ask for it on every event and poll.
const checkouts = new Map<string, { at: number; repo: Promise<string> }>();
export function mainCheckout(cwd: string) {
  const hit = checkouts.get(cwd);
  if (hit && Date.now() - hit.at < 60_000) return hit.repo;
  const repo = exec('git', ['-C', cwd, 'worktree', 'list', '--porcelain']).then(({ stdout }) =>
    stdout.split('\n')[0].replace(/^worktree /, ''),
  );
  repo.catch(() => checkouts.delete(cwd));
  checkouts.set(cwd, { at: Date.now(), repo });
  const oldest = checkouts.keys().next().value;
  if (checkouts.size > 200 && oldest !== undefined) checkouts.delete(oldest);
  return repo;
}
