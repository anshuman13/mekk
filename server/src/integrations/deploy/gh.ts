import type { ExecError } from '../../../../shared/node/exec.js';
import { execText } from '../../execText.js';
import { ghProblem } from '../github.js';

// GitHub did not answer, which says nothing about what was asked.
export class GitHubAway extends Error {
  constructor() {
    super('GitHub does not answer');
  }
}

export const AWAY =
  /timed out|timeout|error connecting|could not resolve host|no such host|dial tcp|connection (?:reset|refused)|unexpected EOF|HTTP 5\d\d/i;

// The reason GitHub gives with a refusal, which gh leaves in what it prints: "User can only have one pending review".
function reason(err: unknown) {
  try {
    const { errors } = JSON.parse((err as ExecError).stdout ?? '') as { errors?: (string | { message?: string })[] };
    return (errors ?? [])
      .map((e) => (typeof e === 'string' ? e : (e.message ?? '')))
      .filter(Boolean)
      .join(', ');
  } catch {
    return '';
  }
}

export async function api(cwd: string, args: string[], input = '') {
  try {
    return await execText('gh', ['api', ...args], { cwd, timeout: 20_000, maxBuffer: 16 * 1024 * 1024, input });
  } catch (err) {
    const text = (err as Error).message;
    if (AWAY.test(text)) throw new GitHubAway();
    const why = /HTTP 4\d\d/.test(text) && reason(err);
    throw new Error(why ? `${text}: ${why}` : ghProblem(text));
  }
}

export async function graphql<T>(cwd: string, query: string, fields: Record<string, string>): Promise<T> {
  const given = Object.entries({ query, ...fields }).flatMap(([k, v]) => ['-f', `${k}=${v}`]);
  return JSON.parse(await api(cwd, ['graphql', ...given])).data;
}
