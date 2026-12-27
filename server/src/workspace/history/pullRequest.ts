import { readFile } from 'node:fs/promises';
import path from 'node:path';
import type { OpenedPull, PullText } from '../../../../shared/protocol.js';
import { z } from 'zod';
import { quickAnswer } from '../../agent/quickAnswer.js';
import { strategyOf } from '../../agent/registry.js';
import { excerptOf } from '../../agent/transcriptText.js';
import { defaultBranch, forgetPrs, openPr, pullOfBranch, signedOut } from '../../integrations/github.js';
import type { Body } from './actionArgs.js';
import { subjectLine } from './commitMessage.js';
import { git } from './gitExec.js';

// The chat a push or a pull request comes from. Its own folder says which account may read it.
export type FromChat = { sessionId: string | null; title: string; cwd: string };

const MAX_TITLE = 70;
// Longer than this the answer is no title.
const NO_TITLE = 120;
const MAX_COMMITS = 50;
const MAX_FILES = 4000;
const MAX_TEMPLATE = 4000;

type Facts = { subjects: string[]; files: string; style: string; template: string; excerpt: string };

export const pullPrompt = (f: Facts) =>
  [
    `Write the title and the description of a pull request. The first line is the title: at most ${MAX_TITLE} characters, no trailing period, in the style of the recent subjects. Then an empty line, then the description in a few plain sentences: what changes for the people who use it, and why.`,
    'No preamble, no quotes around it, no invented ticket numbers. Say only what the commits and the chat show. Leave out secrets and what is not about this change.',
    ...(f.template ? ['', "Fill in the project's template for the description:", f.template] : []),
    '',
    'Recent subjects in this repo, for style:',
    f.style,
    '',
    'Commits of the pull request, newest first:',
    f.subjects.join('\n'),
    '',
    'Changed files:',
    f.files,
    ...(f.excerpt ? ['', 'End of the chat the change was made in:', f.excerpt] : []),
  ].join('\n');

export function readPullText(answer: string) {
  const lines = answer.trim().split('\n');
  const title = subjectLine((lines[0] ?? '').replace(/^\s*(#+\s*|title:\s*)/i, ''));
  if (!title || title.length > NO_TITLE) return undefined;
  return { title, body: lines.slice(1).join('\n').trim() };
}

function plainText(subjects: string[], chatTitle: string) {
  const own = subjects.length === 1 ? subjects[0] : chatTitle || subjects[0] || '';
  return {
    title: own.replace(/\s+/g, ' ').trim().slice(0, MAX_TITLE).trim(),
    body: subjects.map((s) => `- ${s}`).join('\n'),
  };
}

const branchOf = async (cwd: string) => (await git(cwd, ['branch', '--show-current'])).trim();
const linesOf = (text: string) => text.split('\n').filter(Boolean);

async function subjectsOf(cwd: string, base: string) {
  const own = ['log', '--no-merges', `-${MAX_COMMITS}`, '--format=%s'];
  const found = linesOf(await git(cwd, [...own, `origin/${base}..HEAD`, '--'], [0, 128]));
  return found.length ? found : linesOf(await git(cwd, ['log', '-1', '--format=%s'], [0, 128]));
}

async function templateOf(cwd: string) {
  const root = (await git(cwd, ['rev-parse', '--show-toplevel'])).trim();
  const text = await readFile(path.join(root, '.github/pull_request_template.md'), 'utf8').catch(() => '');
  return text.trim().slice(0, MAX_TEMPLATE);
}

const excerptOfChat = async (id: string | null) =>
  id ? excerptOf((await strategyOf(id).transcripts.read(id)) ?? []) : '';

async function written(cwd: string, base: string, subjects: string[], chat: FromChat, ask: typeof quickAnswer) {
  const [files, style, template, excerpt] = await Promise.all([
    git(cwd, ['diff', '--name-status', `origin/${base}...HEAD`, '--'], [0, 128]),
    git(cwd, ['log', '--no-merges', '-10', '--format=%s', `origin/${base}`, '--'], [0, 128]),
    templateOf(cwd),
    excerptOfChat(chat.sessionId).catch(() => ''),
  ]);
  const facts = { subjects, files: files.slice(0, MAX_FILES), style: style.trim(), template, excerpt };
  return readPullText(await ask(pullPrompt(facts), chat.cwd));
}

const texts = new Map<string, { head: string; branch: string; text: Promise<PullText> }>();

// The filled in title and text for a pull request of the branch. The push starts it, so a second ask shares that one. When
// it can't be written the commits say it, and a later ask tries again.
export async function pullText(cwd: string, chat: FromChat, ask = quickAnswer): Promise<PullText> {
  const [head, branch] = await Promise.all([git(cwd, ['rev-parse', 'HEAD']).then((s) => s.trim()), branchOf(cwd)]);
  const hit = texts.get(cwd);
  if (hit?.head === head && hit.branch === branch) return hit.text;
  const write = async (): Promise<PullText> => {
    const base = await defaultBranch(cwd);
    const subjects = await subjectsOf(cwd, base);
    const text = await written(cwd, base, subjects, chat, ask).catch(() => undefined);
    if (!text) forget();
    return { ...(text ?? plainText(subjects, chat.title)), branch, base };
  };
  const entry = { head, branch, text: Promise.resolve().then(write) };
  const forget = () => texts.get(cwd) === entry && texts.delete(cwd);
  texts.set(cwd, entry);
  entry.text.catch(forget);
  return entry.text;
}

const NO_RIGHT = /must be a collaborator|Resource not accessible|correct permissions/i;
const NO_ANSWER =
  /error connecting to|timed out|timeout|no such host|connection (refused|reset)|network is unreachable|deadline exceeded|HTTP 5\d\d|\bEOF$/i;

// Why GitHub did not open it, from what `gh` printed, without a period.
export function whyRefused(text: string, repo: string, base: string) {
  if (NO_RIGHT.test(text)) return `You may not open pull requests in ${repo}`;
  if (/No commits between/i.test(text)) return `${base} has all of it already`;
  if (NO_ANSWER.test(text)) return 'GitHub does not answer';
  return text
    .replace(/^pull request create failed: /, '')
    .replace(/^GraphQL: /, '')
    .replace(/ \(createPullRequest\)/, '')
    .replace(/\s+/g, ' ')
    .trim()
    .replace(/\.$/, '');
}

async function repoName(cwd: string) {
  const url = (await git(cwd, ['config', '--get', 'remote.origin.url'], [0, 1])).trim();
  return /([^/:]+?)(?:\.git)?\/?$/.exec(url)?.[1] ?? 'this project';
}

const refused = (why: string): OpenedPull => ({ state: 'refused', why });

function opened(cwd: string, pr: number): OpenedPull {
  forgetPrs(cwd);
  texts.delete(cwd);
  return { state: 'open', pr };
}

function found(cwd: string, { number, merged }: { number: number; merged: boolean }) {
  const now = opened(cwd, number);
  return merged ? refused(`Pull request #${number} has these commits and is merged`) : now;
}

const EXTRA = z.object({
  draft: z.boolean().optional(),
  reviewers: z
    .array(z.string().regex(/^[\w.-]+(\/[\w.-]+)?$/))
    .max(15)
    .optional(),
  // The branch it goes into, else the default one.
  base: z
    .string()
    .regex(/^[^-\s][^\s]*$/)
    .optional(),
});

export async function openPull(cwd: string, body: Body): Promise<OpenedPull> {
  const title = String(body.title ?? '').trim();
  if (!title) return refused('It needs a title');
  const { base: into, ...extra } = EXTRA.parse({ draft: body.draft, reviewers: body.reviewers, base: body.base });
  const [branch, main] = await Promise.all([branchOf(cwd), defaultBranch(cwd)]);
  const base = into ?? main;
  if (!branch || branch === base) return refused('A pull request needs a branch of its own');
  // The text was written for the branch the app showed.
  if (body.branch && body.branch !== branch) return refused(`The folder is on the branch ${branch} now`);
  return ask(cwd, { branch, base, title, text: String(body.body ?? '').trim(), extra });
}

type Asked = { branch: string; base: string; title: string; text: string; extra: Omit<z.infer<typeof EXTRA>, 'base'> };
async function ask(cwd: string, { branch, base, title, text, extra }: Asked): Promise<OpenedPull> {
  const head = (await git(cwd, ['rev-parse', 'HEAD'])).trim();
  const there = () => pullOfBranch(cwd, branch, head);
  try {
    // An earlier request can have opened it after we stopped waiting for GitHub.
    const before = await there();
    if (before) return found(cwd, before);
    const url = await openPr(cwd, branch, base, title, text, extra);
    const number = Number(/\/pull\/(\d+)/.exec(url)?.[1]) || (await there())?.number;
    return number ? opened(cwd, number) : refused('GitHub did not say which number it has');
  } catch (err) {
    if (signedOut(err)) return { state: 'refused', why: 'You are not signed in to GitHub', signin: true };
    const said = (err as Error).message;
    const now = /already exists/i.test(said) && (await there().catch(() => undefined));
    return now ? found(cwd, now) : refused(whyRefused(said, await repoName(cwd), base));
  }
}
