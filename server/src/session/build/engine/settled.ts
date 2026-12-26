import type { EngineBuild } from './runner.js';
import type { Build } from './types.js';

// What you answered for a task before its build started. A question without an answer is still open.
export type Settled = {
  commands: { command: string; allow: boolean }[];
  questions: { question: string; answer?: string }[];
};

// For all of a feature. What you left open there is for its planning, which gives it to the task that needs it.
function ofFeature(b: Build, n: number): Settled | undefined {
  const s = b.features.find((f) => f.tasks.includes(n))?.settled;
  return s && { ...s, questions: s.questions.filter((q) => q.answer) };
}

// What you answered for a task, or for the feature it belongs to.
export const settledFor = (b: Pick<EngineBuild, 'settled' | 'build'>, n: number) =>
  b.settled?.[n] ?? ofFeature(b.build, n);

const quoted = (list: string[]) => list.map((c) => `\n${c}`).join('');

// For the task's brief.
export function settledBrief(s?: Settled) {
  if (!s) return '';
  const may = s.commands.filter((c) => c.allow).map((c) => c.command);
  const not = s.commands.filter((c) => !c.allow).map((c) => c.command);
  const said = s.questions.flatMap((q) => (q.answer ? [`"${q.question}" The user decided: ${q.answer}`] : []));
  const open = s.questions.flatMap((q) => (q.answer ? [] : [q.question]));
  return [
    ...(may.length
      ? [
          `The user allows these commands for this task. Run them exactly as written, each as a call of its own:${quoted(may)}`,
        ]
      : []),
    ...(not.length ? [`The user refused these commands. Do the task without them:${quoted(not)}`] : []),
    ...(said.length ? [`Decided before the build started:${quoted(said)}`] : []),
    ...(open.length
      ? [`Not decided yet. Do what does not depend on it, then ask it with task_blocked:${quoted(open)}`]
      : []),
  ]
    .map((t) => `\n\n${t}`)
    .join('');
}

// Your answer to a tool call the agent needs permission for. Undefined when you have to be asked: only the very same
// command counts, and nothing else about the call may be unusual.
export function settledAnswer(s: Settled | undefined, tool: string, input: Record<string, unknown>) {
  if (tool !== 'Bash' || typeof input.command !== 'string' || input.dangerouslyDisableSandbox) return undefined;
  const command = input.command.trim();
  return s?.commands.find((c) => c.command === command)?.allow;
}
