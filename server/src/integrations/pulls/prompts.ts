// What a chat is told about a pull request.
import type { PullRequestDetail } from '../../../../shared/protocol.js';

type Pr = { number: number; title: string; branch: string };
type FailedCheck = { name: string; log?: string };

const FIX_LOG_LINES = 80;

const logTail = (log: string) =>
  log
    .split('\n')
    .filter((l) => l.trim())
    .slice(-FIX_LOG_LINES)
    .join('\n');

export const logPart = (log: string) =>
  log
    ? `The last ${FIX_LOG_LINES} lines of its failed log:\n\n\`\`\`\n${logTail(log)}\n\`\`\``
    : 'No log was available for this check.';

// What reviewers want changed: the last word of each one who asks for changes, and the open comments on lines.
export function wishesOf(d: PullRequestDetail): string[] {
  const last = new Map(d.reviews.filter((r) => r.state !== 'COMMENTED').map((r) => [r.author, r]));
  const asked = [...last.values()].filter((r) => r.state === 'CHANGES_REQUESTED' && r.body);
  const open = (d.threads ?? []).filter((t) => !t.solved);
  return [
    ...asked.map((r) => `${r.author} asks for changes:\n${r.body}`),
    ...open.map((t) => {
      const said = t.comments.map((c) => `${c.author}: ${c.text}`).join('\n');
      return `${t.path}${t.line ? `:${t.line}` : ''}\n${said}`;
    }),
  ];
}

export function fixPrompt(pr: Pr, checks: FailedCheck[], wishes: string[]) {
  const where = `pull request #${pr.number} (${pr.title}, branch ${pr.branch})`;
  const names = checks.map((c) => `"${c.name}"`).join(', ');
  const failed =
    checks.length === 1 ? `The check ${names} failed on ${where}.` : `These checks failed on ${where}: ${names}.`;
  const last = !wishes.length
    ? 'Fix the failure and run the checks. Do not push.'
    : checks.length
      ? 'Fix the failure, do what the reviewers ask for and run the checks. Do not push.'
      : 'Do what the reviewers ask for and run the checks. Do not push.';
  return [
    checks.length ? failed : `Reviewers want something changed in ${where}.`,
    ...checks
      .filter((c) => c.log !== undefined)
      .map((c) => `${checks.length > 1 ? `The check "${c.name}". ` : ''}${logPart(c.log ?? '')}`),
    ...(wishes.length ? ['What the reviewers wrote:', ...wishes] : []),
    last,
  ].join('\n\n');
}

export const solvePrompt = (pr: Pr, base: string) =>
  [
    `Pull request #${pr.number} (${pr.title}, branch ${pr.branch}) has conflicts with ${base}.`,
    `Get the newest ${base} into its branch and solve the conflicts, so that both changes keep working. Run the checks. Do not push.`,
  ].join('\n\n');

export const openPrompt = (pr: Pr) =>
  [
    `This folder has pull request #${pr.number} (${pr.title}), on a branch of its own. The pull request's branch is ${pr.branch}.`,
    'Say in one or two sentences that it is ready here, and offer to start the project so that I can try it. Do not start or change anything before I answer.',
  ].join('\n\n');
