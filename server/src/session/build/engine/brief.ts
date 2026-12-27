import { mkdir, readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { notesPath } from '../../../../../shared/build/build.js';
import { linkedParts, taskList, taskPart } from '../../../../../shared/build/taskPart.js';
import { promptOnDisk } from '../../../workspace/mekk.js';
import type { EngineBuild } from './runner.js';
import { featureOfTask, isLastGroup, wholeOf } from './features.js';
import { screensOf, shotsDir, sketchLines } from './screens.js';
import { settledBrief, settledFor } from './settled.js';
import { lacksPackages, treeOf } from './lane/trees.js';
import type { EngineFeature, ResumeWhy } from './types.js';
import { featureSpec, readyFile, specFile } from './whole.js';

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
  return `Its screens have an approved sketch, with a picture of each state in light and dark. Look at them before you build:\n${sketchLines(b, n, drawn).join('\n')}\nWhen all your work is done and before the last task_done, open the app once, in the way this project's AGENTS.md says, take a picture of these screens in ${dir}, compare them with the sketch and correct what differs. Then stop what you started. Test nothing else there: the finished feature is tested later.`;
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
  return `${chat ? FIX_BRIEF : ''}Task ${n} of ${b.build.tasks.length} of a build. Read ${part}, which holds what this task needs from the spec and the notes. If something is missing there, search ${look} for it by name; do not read them whole.${await place(b, n)} Do only this task.${now(piece)} ${TESTS} When it is finished, call task_done. Mekk then ${checks}commits it${piece ? ' and gives you the next subtask' : ''}. Do not push. ${await lookPart(b, n)} Give every command that can hang a time limit of 2 minutes or less. Do not edit the spec or its notes. If you need a decision from the user or cannot go on, call task_blocked. Only you make these two calls, never a helper.${settledBrief(settledFor(b, n))}`;
}

const ALWAYS =
  "Call task_blocked only when a choice could lose data or can't be undone. Give every command that can hang a time limit of 2 minutes or less.";

// When a build writes a test. The Planner, the Builder and the Reviewer all go by it.
export const TESTS =
  "Most tasks need no test. Test only core logic, where a mistake costs data, money or trust: sending, permissions, saved data, sync, and the parsers and limits under them. One short test for each rule, that fails when the rule breaks. None for a screen, layout, wording or the order of a list, and none that repeats another. When unsure, write none. The project's own rule on tests comes first.";

const READ_LITTLE =
  'Start with the files and functions the task names, and search when something is missing. Read only the parts of a file you need, and a whole one only when you need all of it.';

// The pictures of the approved sketches, and what to do with them. Only the last agent of the feature compares.
async function sketchPart(b: EngineBuild, n: number) {
  const screens = screensOf(b, n);
  if (!screens.some((s) => s.version)) return 'Start no app, emulator or test server. The review tests the feature.';
  const lines = sketchLines(b, n, screens).join('\n');
  if (!isLastGroup(b.build, n))
    return `The sketches of the feature, for the parts you build. Start no app, emulator or test server: the builder of the last group compares the screens.\n${lines}`;
  await mkdir(shotsDir(b, n), { recursive: true });
  return `After the last task, open the app once and compare your screens with their sketches, in every state. Correct what differs, then stop what you started. The review tests the rest.\n${lines}`;
}

const MEMORY =
  'with what a later task needs: what is there now, the functions to use and the patterns to copy. Your chat can be shortened between two tasks, and what is not in the file is gone then.';

// For the agent that builds a whole feature, or one group of its tasks.
export async function wholeBrief(b: EngineBuild, n: number) {
  const f = featureOfTask(b.build, n) as EngineFeature;
  const { group } = b.build.tasks[n - 1];
  const file = await readyFile(b, f);
  const what = group
    ? `Build the group "${group}" of the feature in ${file}: the tasks under that heading, in order. Other builders build the other groups, and what they wrote under their tasks tells you what is there.`
    : `Build the feature in ${file}. Do its tasks in order.`;
  return [
    `${what} If some of yours are ticked, an earlier agent did them.${await place(b, n)}`,
    `After each task, tick it and write a "Know" line under it ${MEMORY} Then call task_done. Mekk runs the check and commits, or sends back the errors. Do not push.`,
    READ_LITTLE,
    `${TESTS} Write the tests your tasks name. Add another one only when this rule asks for it, as a case in an existing test where you can.`,
    'If the code has changed since the tasks were written, correct the tasks and go on.',
    await sketchPart(b, n),
    `${ALWAYS}${settledBrief(settledFor(b, n))}`,
  ].join('\n\n');
}

// What the chat of a builder keeps when Mekk shortens it between two tasks.
export function keepBrief(b: EngineBuild, n: number) {
  if (n > b.build.tasks.length) return undefined;
  const f = wholeOf(b.build, n);
  const file = f && featureSpec(b, f);
  if (!file) return undefined;
  const { group } = b.build.tasks[n - 1];
  return `Keep what the next tasks of ${group ? `the group "${group}" in ` : ''}${file} need: what is built, the functions to use and the patterns to copy, by their real names. Keep the rules of your first message too.`;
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
  return `${rest}${what}\n${list}\n\nMekk runs the check and commits, or sends back the errors. Do not push.${await place(b, n)} ${TESTS} ${ALWAYS}${settledBrief(settledFor(b, n))}`;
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
