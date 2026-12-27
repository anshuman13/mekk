import { historyAction } from './actions.js';
import { blame, fileLog } from './blame.js';
import { commitDetail, revTree } from './commit.js';
import { type AskHost, bringCopyBack, keptCopies, keptCopy, keptCopyFile, removeCopy } from '../kept/copies.js';
import { commitMessage } from './commitMessage.js';
import { blobAt, commitStats, compareRefs, fileAt, graphPage, searchCommits } from './graph.js';
import { branchPrs } from '../../integrations/github.js';
import { gitOutput, stopGit } from './gitExec.js';
import { gitNext, startGit } from './next.js';
import { conflictFile, conflictState } from './places.js';
import { patchOf } from './patch.js';
import { type FromChat, openPull, pullText } from './pullRequest.js';
import { pushNow, startPush, stopPush } from './push.js';
import { gitRefs, reflog } from './refs.js';

const READS: Record<string, (cwd: string, query: URLSearchParams) => Promise<unknown>> = {
  graph: graphPage,
  search: searchCommits,
  stats: commitStats,
  file: fileAt,
  blob: blobAt,
  compare: compareRefs,
  refs: gitRefs,
  reflog,
  blame,
  details: commitDetail,
  tree: revTree,
  patch: patchOf,
  prs: branchPrs,
  next: gitNext,
  conflicts: conflictState,
  conflict: conflictFile,
  push: async (cwd) => pushNow(cwd),
  output: async (cwd) => gitOutput(cwd),
};

// Text that left the files and can come back. The copies of a chat are written by the agent host.
function copyRead(cwd: string, route: string, query: URLSearchParams, ask: AskHost) {
  const id = query.get('id') ?? '';
  if (route === 'copies') return keptCopies(cwd);
  if (route === 'copy') return keptCopy(cwd, id, ask);
  if (route === 'copy-file') return keptCopyFile(cwd, id, query.get('path') ?? '', ask);
}

function copyWrite(cwd: string, route: string, body: Record<string, unknown>, ask: AskHost) {
  if (route === 'copy-back') return bringCopyBack(cwd, body, ask);
  if (route === 'copy-remove') return removeCopy(cwd, String(body.id ?? ''), ask);
}

function write(cwd: string, route: string, query: URLSearchParams, body: Record<string, unknown>, chat: FromChat) {
  if (route === 'output/stop') {
    const id = Number(query.get('id'));
    return Promise.resolve(stopPush(cwd, id) ?? stopGit(cwd, id));
  }
  if (route === 'push' && body.start === true)
    return startPush(cwd, body.pull === true, chat).then((push) => ({ ok: true, push }));
  if (route === 'open-pull') return openPull(cwd, body);
  if (route === 'init') return startGit(cwd);
  return route === 'commit-message' ? commitMessage(cwd, body) : historyAction(cwd, route, body);
}

// The Source Control history routes under /api/git/; undefined for a route this folder does not serve.
// `log` with a path is file or line history; without one it stays `gitRoute`'s commits-since list.
export function historyRoute(
  cwd: string,
  route: string,
  query: URLSearchParams,
  body: Record<string, unknown> | null,
  chat: FromChat,
  ask: AskHost,
): Promise<unknown> | undefined {
  if (body) return copyWrite(cwd, route, body, ask) ?? write(cwd, route, query, body, chat);
  const copies = copyRead(cwd, route, query, ask);
  if (copies) return copies;
  if (route === 'pull-text') return pullText(cwd, chat);
  if (route === 'log') return query.get('path') ? fileLog(cwd, query) : undefined;
  return Object.hasOwn(READS, route) ? READS[route](cwd, query) : undefined;
}
