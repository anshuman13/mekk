import { execText } from '../../execText.js';
import { ghProblem } from '../github.js';

// GitHub did not answer, which says nothing about what was asked.
export class GitHubAway extends Error {
  constructor() {
    super('GitHub does not answer');
  }
}

const AWAY =
  /timed out|timeout|error connecting|could not resolve host|no such host|dial tcp|connection (?:reset|refused)|unexpected EOF|HTTP 5\d\d/i;

export async function api(cwd: string, args: string[], input = '') {
  try {
    return await execText('gh', ['api', ...args], { cwd, timeout: 20_000, maxBuffer: 16 * 1024 * 1024, input });
  } catch (err) {
    const text = (err as Error).message;
    throw AWAY.test(text) ? new GitHubAway() : new Error(ghProblem(text));
  }
}

export async function graphql<T>(cwd: string, query: string, fields: Record<string, string>): Promise<T> {
  const given = Object.entries({ query, ...fields }).flatMap(([k, v]) => ['-f', `${k}=${v}`]);
  return JSON.parse(await api(cwd, ['graphql', ...given])).data;
}
