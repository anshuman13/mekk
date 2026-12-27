// A chat that repairs the failed checks of main, in a folder of its own, so the chat's branch stays as it is.
import { git, mainCheckout } from '../../workspace/git.js';
import { type Check, checkState, failedLog } from '../github.js';
import { logPart } from '../pulls/prompts.js';
import { ownFolder } from '../pullFolder.js';
import { names } from './page.js';
import { find } from './version.js';

const MOST_LOGS = 3;
const nameOf = (c: Check) => c.name || c.context || '';

export async function fixMain(cwd: string, repo: string) {
  const { main } = await find(cwd, repo, '');
  const failed = (main.commit.statusCheckRollup?.contexts.nodes ?? []).filter((c) => checkState(c) === 'failure');
  if (!failed.length) throw new Error(`No check of ${main.name} is failed now`);
  const checkout = await mainCheckout(cwd);
  const folder = async () => {
    await git(checkout, ['fetch', '-q', 'origin', main.name]);
    return ownFolder(checkout, `fix ${main.name}`, main.commit.oid);
  };
  const [dir, ...logs] = await Promise.all([
    folder(),
    ...failed.slice(0, MOST_LOGS).map((c) => failedLog(cwd, c.detailsUrl || c.targetUrl || '')),
  ]);
  const text = [
    `${failed.length === 1 ? 'A check' : `${failed.length} checks`} failed on ${main.name}: ${names(failed.map(nameOf), failed.length)}. This folder has its newest commit, on a branch of its own.`,
    ...logs.map((log, i) => `The check "${nameOf(failed[i])}". ${logPart(log)}`),
    'Fix what failed and run the checks. Do not push or deploy.',
  ].join('\n\n');
  return { cwd: dir, text };
}
