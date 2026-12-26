import { mkdir, readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { notesPath } from '../../../../../shared/build/build.js';
import { linkedParts, taskList, taskPart } from '../../../../../shared/build/taskPart.js';
import { lookAt } from '../design/designFiles.js';
import { promptOnDisk } from '../../../workspace/mekk.js';
import type { EngineBuild } from './runner.js';
import { screensOf, shotsDir } from './screens.js';
import { settledBrief, settledFor } from './settled.js';
import { lacksPackages, treeOf } from './lane/trees.js';
import type { EngineFeature, EngineScreen, ResumeWhy } from './types.js';
import { featureOfTask, featureSpec, readyFile, specFile } from './whole.js';

const textOf = (file: string) => readFile(file, 'utf8').catch(() => '');

// What the task needs from the spec and the notes, in <slug>.tasks/<place>.md. Returns that file.
async function writePart(b: EngineBuild, n: number) {
  const file = specFile(b);
  const text = await readFile(file, 'utf8');
  const notes = { path: notesPath(b.spec), text: await textOf(notesPath(file)) };
  const parts = [];
  for (const rel of linkedParts(text)) {
    const found = await textOf(path.join(path.dirname(file), rel));
    if (found) parts.push({ path: path.join(path.dirname(b.spec), rel), text: found });
  }
  const dir = file.replace(/\.\w+$/, '.tasks');
  await mkdir(dir, { recursive: true });
  const out = path.join(dir, `${n}.md`);
  const screens = b.build.screens ?? [];
  await writeFile(out, promptOnDisk(b.home, taskPart({ path: b.spec, text }, notes, parts, n, screens)));
  return out;
}

async function place(b: EngineBuild, n: number) {
  const tree = treeOf(b, n);
  if (!tree) return '';
  const install = (await lacksPackages(tree))
    ? ' Its packages are not installed yet: install them first, in the background and with a time limit.'
    : '';
  return ` You work in a git worktree of your own, ${tree.dir}, on the branch ${tree.branch}. Stay on that branch.${install} Other tasks run at the same time, and the build merges and checks your commits itself. Never write to ${b.cwd} or change its branch, and merge only a commit that the build names.`;
}

// What the agent is to do now, of a task with subtasks.
const now = (piece: string) =>
  piece
    ? ` The task has subtasks, and Mekk gives them to you one at a time. Build only ${piece}, now. What is before it is done and committed.`
    : '';

// A task that builds a screen with a sketch looks at it itself, so the review finds less to send back.
async function lookPart(b: EngineBuild, n: number) {
  const drawn = screensOf(b, n).filter((s) => s.version);
  if (!drawn.length)
    return 'Start no app, emulator or test server and take no pictures: the finished feature is tested later.';
  const dir = shotsDir(b, n);
  await mkdir(dir, { recursive: true });
  const list = drawn.map(
    (s) => `${s.name} (${s.states.join(', ')}): ${lookAt(b.home, b.design ?? '', s.id, s.version ?? 1)}`,
  );
  return `Its screens have an approved sketch, with a picture of each state in light and dark. Look at them before you build: ${list.join('; ')}. When all your work is done and before the last task_done, open the app once, in the way this project's AGENTS.md says, take a picture of these screens in ${dir}, compare them with the sketch and correct what differs. Then stop what you started. Test nothing else there: the finished feature is tested later.`;
}

// Goes before the brief of a fix, in the chat that built what is wrong.
const FIX_BRIEF =
  'What you built in this chat was tested, and something is wrong. You fix it here, as a new task. Files may have changed since. ';

// piece: the subtask it is at.
export async function taskBrief(b: EngineBuild, n: number, piece = '', chat = false) {
  const part = await writePart(b, n);
  const spec = treeOf(b, n) ? specFile(b) : b.spec;
  const agreed = featureSpec(
    b,
    b.build.features.find((f) => f.tasks.includes(n)),
  );
  const look = `${agreed ? `${agreed}, which has what the user agreed on for its feature, then ` : ''}${spec} and ${notesPath(spec)}`;
  const { command } = b.build.check;
  const checks = command
    ? `runs \`${command}\` on what you changed, so do not run that yourself. It sends back an error, or `
    : '';
  return `${chat ? FIX_BRIEF : ''}Task ${n} of ${b.build.tasks.length} of a build. Read ${part}, which holds what this task needs from the spec and the notes. If something is missing there, search ${look} for it by name; do not read them whole.${await place(b, n)} Do only this task.${now(piece)} When it is finished, call task_done. Mekk then ${checks}commits it${piece ? ' and gives you the next subtask' : ''}. Do not push. ${await lookPart(b, n)} Give every command that can hang a time limit of 2 minutes or less. Do not edit the spec or its notes. If you need a decision from the user or cannot go on, call task_blocked. Only you make these two calls, never a helper.${settledBrief(settledFor(b, n))}`;
}

const ALWAYS =
  "Call task_blocked only when a choice could lose data or can't be undone. Give every command that can hang a time limit of 2 minutes or less.";

// The pictures of the approved sketches, by screen.
export const sketches = (b: EngineBuild, screens: EngineScreen[]) =>
  screens
    .filter((s) => s.version)
    .map((s) => `${s.name} (${s.states.join(', ')}): ${lookAt(b.home, b.design ?? '', s.id, s.version ?? 1)}`)
    .join('; ');

// For the one agent that builds a whole feature.
export async function wholeBrief(b: EngineBuild, n: number) {
  const f = featureOfTask(b.build, n) as EngineFeature;
  const drawn = sketches(b, screensOf(b, n));
  return [
    `Build the feature in ${await readyFile(b, f)}. Do its tasks in order. If some are ticked, an earlier agent did them.${await place(b, n)}`,
    'After each task, tick it, add a "Know" line if a later task needs one, and call task_done. Mekk runs the check and commits, or sends back the errors. Do not push.',
    'If the code has changed since the tasks were written, correct the tasks and go on.',
    drawn
      ? `After the last task, open the app once and compare your screens with their sketches: ${drawn}. Correct what differs, then stop what you started. The review tests the rest.`
      : 'Start no app, emulator or test server. The review tests the feature.',
    `${ALWAYS}${settledBrief(settledFor(b, n))}`,
  ].join('\n\n');
}

// What went wrong with a feature that is built. chat: in the chat of the agent that built it.
export async function fixBrief(b: EngineBuild, n: number, chat: boolean) {
  const f = featureOfTask(b.build, n) as EngineFeature;
  const task = b.build.tasks[n - 1];
  const found = b.build.steps?.flatMap((s) => s.out?.findings ?? []).filter((x) => x.task === task.text) ?? [];
  const lines = found.length
    ? found.map((x) => x.text)
    : (taskList(await readFile(specFile(b), 'utf8'))[n - 1]?.lines ?? [task.text]);
  const what = found.length
    ? 'The review found these bugs. Fix them, look at what you changed in the app, and call task_done:'
    : 'Do this for the feature, and call task_done:';
  const list = lines.map((l) => `- ${l.trim()}`).join('\n');
  const rest = chat ? '' : `The feature in ${await readyFile(b, f)} is built. `;
  return `${rest}${what}\n${list}\n\nMekk runs the check and commits, or sends back the errors. Do not push.${await place(b, n)} ${ALWAYS}${settledBrief(settledFor(b, n))}`;
}

const CUT: Partial<Record<ResumeWhy, string>> = {
  limit: 'The usage limit cut you off, and it has reset.',
  crash: 'The connection or your process was lost.',
  restart: 'Mekk restarted.',
  stall:
    'You showed no activity for 8 minutes, so you were stopped. Give a command that can hang a time limit, and let a long one print its progress.',
  paused: 'The build was paused, and it goes on now.',
};

// The session still holds the brief, so this only says what happened. A message for the agent stands for itself.
export function resumeBrief(why: ResumeWhy, message: boolean, piece = '') {
  const cut = CUT[why];
  if (!cut) return message ? '' : 'Go on with the task.';
  const at = piece ? ` You are at ${piece}. Call task_done when it is finished: Mekk checks and commits it.` : '';
  return `${cut} A command that ran then may have stopped halfway: look at git status and what it left, then go on with the task where you were.${at}`;
}
