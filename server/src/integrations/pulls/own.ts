// What you do to a pull request beside reviewing and merging it: its text, its reviewers, its checks, an answer to a
// comment, and Merge when ready.
import { z } from 'zod';
import type { MergeWay } from '../../../../shared/protocol.js';
import { BadRequest } from '../../../../shared/node/http.js';
import { api, graphql } from '../deploy/gh.js';
import { gh, repoKey } from '../github.js';
import { changedPull, threadsOf } from './detail.js';
import { readDraft } from './draft.js';
import { commitOf, isSeen, refuse } from './send.js';
import { isWay } from './way.js';

const text = z.string().trim().min(1);
const BODY = {
  edit: z.object({ title: text, body: z.string() }),
  close: z.object({}),
  'ask-for': z.object({ name: z.string().regex(/^[\w.-]+(\/[\w.-]+)?$/, 'That is no name on GitHub') }),
  say: z.object({ text }),
  reply: z.object({ thread: text, text }),
  rerun: z.object({ url: text }),
  auto: z.object({ on: z.boolean(), sha: z.string().optional(), method: z.string().optional() }),
};
type Act = keyof typeof BODY;
export const isOwnAct = (a: string): a is Act => Object.hasOwn(BODY, a);

const bodyOf = <A extends Act>(act: A, body: unknown): z.infer<(typeof BODY)[A]> => {
  const read = BODY[act].safeParse(body);
  if (!read.success) throw new BadRequest(read.error.issues[0].message);
  return read.data as z.infer<(typeof BODY)[A]>;
};

const WAYS: Record<MergeWay, string> = { squash: 'SQUASH', merge: 'MERGE', rebase: 'REBASE' };
// Not `gh pr merge --auto`: that one merges at once when GitHub requires nothing, also while checks run.
const AUTO = `mutation($id: ID!, $sha: GitObjectID!, $way: PullRequestMergeMethod!) {
  enablePullRequestAutoMerge(input: { pullRequestId: $id, expectedHeadOid: $sha, mergeMethod: $way }) { clientMutationId }
}`;

// Why GitHub does not wait and merge by itself.
export function whyNotAuto(said: string) {
  if (/auto.?merge is not allowed/i.test(said))
    return 'This project does not allow Merge when ready. It is a setting of the repository on GitHub, called auto-merge.';
  if (/clean status|unstable status/i.test(said))
    return 'GitHub has nothing to wait for: this project requires no check and no review before a merge.';
  return said.replace(/^gh: /, '');
}

async function auto(cwd: string, n: string, body: Record<string, unknown>) {
  const { on, method } = bodyOf('auto', body);
  if (!on) {
    await gh(cwd, 'pr', 'merge', n, '--disable-auto');
    return;
  }
  const sha = commitOf(body, 'merged');
  if (!isSeen(await readDraft(repoKey(cwd), n), sha)) refuse(cwd, n, 'merged');
  const { id, headRefOid } = JSON.parse(await gh(cwd, 'pr', 'view', n, '--json', 'id,headRefOid'));
  if (headRefOid !== sha) refuse(cwd, n, 'merged');
  try {
    await graphql(cwd, AUTO, { id, sha, way: WAYS[isWay(method) ? method : 'squash'] });
  } catch (err) {
    throw new Error(whyNotAuto((err as Error).message));
  }
}

async function reply(cwd: string, n: string, body: unknown) {
  const { thread, text } = bodyOf('reply', body);
  const to = (await threadsOf(cwd, n)).find((t) => t.id === thread);
  if (!to) throw new Error('The comment you answer is no longer on GitHub');
  const path = `repos/{owner}/{repo}/pulls/${n}/comments/${to.first}/replies`;
  await api(cwd, ['--method', 'POST', path, '--input', '-'], JSON.stringify({ body: text }));
}

async function rerun(cwd: string, body: unknown) {
  const [, run, job] = /\/actions\/runs\/(\d+)(?:\/job\/(\d+))?/.exec(bodyOf('rerun', body).url) ?? [];
  if (!run) throw new Error('This check does not run on GitHub, so it is started again where it runs');
  await gh(cwd, 'run', 'rerun', ...(job ? ['--job', job] : [run, '--failed']));
}

const ACTS: Record<Act, (cwd: string, n: string, body: Record<string, unknown>) => Promise<unknown>> = {
  edit: (cwd, n, body) => {
    const { title, body: about } = bodyOf('edit', body);
    return gh(cwd, 'pr', 'edit', n, '--title', title, '--body', about);
  },
  close: (cwd, n) => gh(cwd, 'pr', 'close', n),
  'ask-for': (cwd, n, body) => gh(cwd, 'pr', 'edit', n, '--add-reviewer', bodyOf('ask-for', body).name),
  say: (cwd, n, body) => gh(cwd, 'pr', 'comment', n, '--body', bodyOf('say', body).text),
  reply,
  rerun: (cwd, _, body) => rerun(cwd, body),
  auto,
};

export async function ownAct(cwd: string, n: string, act: Act, body: Record<string, unknown>) {
  await ACTS[act](cwd, n, body);
  changedPull(cwd, n);
  return { ok: true };
}

// Who can be asked for a review.
export async function reviewersOf(cwd: string) {
  const out = await api(cwd, ['repos/{owner}/{repo}/assignees?per_page=100', '--jq', '.[].login']);
  return { people: out.split('\n').filter(Boolean) };
}

const COMMIT = /^[0-9a-f]{40}$/i;

// What one commit changed, as a patch.
export async function commitOfPull(cwd: string, q: URLSearchParams) {
  const sha = q.get('sha') ?? '';
  if (!COMMIT.test(sha)) throw new BadRequest('It needs a commit');
  const at = `repos/{owner}/{repo}/commits/${sha}`;
  return { diff: await api(cwd, ['-H', 'Accept: application/vnd.github.diff', at]) };
}

// The text of a file as the pull request has it, for the lines its patch leaves out.
export async function fileOf(cwd: string, q: URLSearchParams) {
  const [path, sha] = [q.get('path') ?? '', q.get('sha') ?? ''];
  if (!path || !COMMIT.test(sha)) throw new BadRequest('It needs a path and a commit');
  const at = `repos/{owner}/{repo}/contents/${path.split('/').map(encodeURIComponent).join('/')}?ref=${sha}`;
  return { content: await api(cwd, ['-H', 'Accept: application/vnd.github.raw', at]) };
}
