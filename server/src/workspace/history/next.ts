import { existsSync, realpathSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import type { GitNext, UnpushedCommit } from '../../../../shared/protocol.js';
import { inside } from '../../../../shared/util.js';
import { defaultBase, noGit } from '../git.js';
import { git, writeGit } from './gitExec.js';
import { operation } from './graph.js';
import { denied } from './guard.js';
import { lastPush, unpushedCount } from './push.js';

const SHOWN = 20;
// Of the branch's own commits, and of the latest when it has none.
const OWN = 50;
const LATEST = 10;

async function unpushedCommits(cwd: string): Promise<UnpushedCommit[]> {
  const [out, email] = await Promise.all([
    git(
      cwd,
      [
        'log',
        `--max-count=${SHOWN}`,
        '--format=%x1e%H%x1f%s%x1f%ct%x1f%an%x1f%ae%x1f',
        '--shortstat',
        '--diff-merges=first-parent',
        'HEAD',
        '--not',
        '--remotes',
      ],
      [0, 128],
    ),
    git(cwd, ['config', 'user.email'], [0, 1]),
  ]);
  return out
    .split('\x1e')
    .slice(1)
    .map((row) => {
      const [hash, subject, at, author, mail, stat = ''] = row.split('\x1f');
      const files = Number(/(\d+) files? changed/.exec(stat)?.[1] ?? 0);
      return { hash, subject, at: Number(at) * 1000, author, mine: mail === email.trim(), files };
    });
}

async function recentCommits(cwd: string): Promise<GitNext['recent']> {
  const log = (max: number, range: string) =>
    git(cwd, ['log', `--max-count=${max}`, '--format=%x1e%H%x1f%s%x1f%ct', range], [0, 128]);
  const own = await log(OWN, `${await defaultBase(cwd)}..HEAD`);
  return (own || (await log(LATEST, 'HEAD')))
    .split('\x1e')
    .slice(1)
    .map((row) => {
      const [hash, subject, at] = row.trim().split('\x1f');
      return { hash, subject, at: Number(at) * 1000 };
    });
}

export async function gitNext(cwd: string): Promise<GitNext> {
  let remotes: string;
  try {
    remotes = await git(cwd, ['remote']);
  } catch (err) {
    if (noGit(err)) return { git: false, remote: false, unpushed: 0, commits: [] };
    throw err;
  }
  const [op, unpushed] = await Promise.all([operation(cwd), unpushedCount(cwd)]);
  const [commits, recent, push] = await Promise.all([
    unpushed ? unpushedCommits(cwd) : [],
    recentCommits(cwd),
    lastPush(cwd, unpushed, op !== undefined),
  ]);
  return {
    git: true,
    remote: remotes.trim() !== '',
    ...(op && { operation: op }),
    unpushed,
    commits,
    recent,
    ...(push && { push }),
  };
}

// All files of a new repository are ticked, so these must not be among them.
const IGNORED = ['.env', '.env.*', 'node_modules/', '.DS_Store'];

export async function startGit(cwd: string, home = os.homedir()) {
  if (inside(realpathSync(home), realpathSync(cwd)))
    throw new Error('Your home folder cannot be in git. Use the folder of one project');
  const hit = denied(cwd, ['init']);
  if (hit) throw new Error(`Blocked by the deny rules: ${hit}`);
  const there = await git(cwd, ['rev-parse', '--git-dir']).catch((err) => {
    if (noGit(err)) return '';
    throw err;
  });
  if (there) throw new Error('This folder is in git already');
  await writeGit(cwd, ['init', '-q']);
  const ignore = path.join(cwd, '.gitignore');
  if (!existsSync(ignore)) writeFileSync(ignore, `${IGNORED.join('\n')}\n`);
  return { ok: true };
}
