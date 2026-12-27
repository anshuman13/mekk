import { historyAction } from './actions.js';
import { blame, fileLog } from './blame.js';
import { commitDetail, revTree } from './commit.js';
import { commitMessage } from './commitMessage.js';
import { blobAt, commitStats, compareRefs, fileAt, graphPage, searchCommits } from './graph.js';
import { branchPrs } from '../../integrations/github.js';
import { gitOutput, stopGit } from './gitExec.js';
import { gitNext, startGit } from './next.js';
import { patchOf } from './patch.js';
import { type FromChat, openPull, pullText } from './pullRequest.js';
import { startPush, stopPush } from './push.js';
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
  output: async (cwd) => gitOutput(cwd),
};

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
) {
  if (body) return write(cwd, route, query, body, chat);
  if (route === 'pull-text') return pullText(cwd, chat);
  if (route === 'log') return query.get('path') ? fileLog(cwd, query) : undefined;
  return Object.hasOwn(READS, route) ? READS[route](cwd, query) : undefined;
}
