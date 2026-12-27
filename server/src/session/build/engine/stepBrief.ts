import { featureSpec, specFile } from './whole.js';
import { existsSync } from 'node:fs';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { hhmm, notesPath } from '../../../../../shared/build/build.js';
import { APP_VIEW } from '../../../../../shared/build/design.js';
import { READ_SKETCH_GUIDE } from '../../../guides/guides.js';
import { planBrief } from './planning.js';
import { factsOf, leftFeatures, leftTasks } from './result.js';
import { featuresOf, stepsOf } from './features.js';
import { TESTS } from './brief.js';
import type { EngineBuild } from './runner.js';
import { shotsDir, sketchLines } from './screens.js';
import type { EngineTask } from './types.js';

// What the agents of the steps beside the tasks are told. Each starts fresh and built nothing itself.

const HANDS_OFF = 'Change no code, no design, no spec and no notes.';
const last = (tool: string) =>
  ` Take as many turns as you need. Only ${tool} finishes this, and only you call it, never a helper. Nobody answers questions here.`;

function checkText(b: EngineBuild) {
  const { result, command } = factsOf(b).check;
  if (result === 'none') return 'No check command ran.';
  const app = result === 'passed' ? ' If it built the app, use that one and compile nothing again.' : '';
  return `The check command \`${command}\` ${result} on this commit in ${b.cwd}, so do not run it again.${app}`;
}

// Mekk's own script for its two apps. Another project has none and gets no line.
function appTools(b: EngineBuild, again: boolean) {
  if (!existsSync(path.join(b.cwd, 'scripts/apps.ts'))) return [];
  const saved = again
    ? 'Run the steps an earlier review saved in .retest again with `bun scripts/apps.ts retest <name>`.'
    : 'Save the steps you test with `drive --save <name>`, so that a later review can run them again.';
  return [`Open and use the apps with \`bun scripts/apps.ts launch|drive|inspect|compare\`. ${saved}`];
}

const RULES = [
  '- **Fix it yourself** when the feature file or sketch shows the right result and the fix is small and local, such as spacing, colour, wording or a missing state. Look at it again afterwards.',
  "- **Send it back** when something agreed on doesn't work, something that worked before is broken, data can be lost, or it is unsafe. Also when the fix changes saved data or how the apps talk to the server, however small.",
  '- **Put it on the Board** when it is real and the feature works without it.',
  "- **Leave it to the user** when the feature file doesn't say what is right.",
];
const DONE =
  'Do not commit: Mekk runs the check on what you fixed and commits it. Only you call review_done, never a helper, and nobody answers questions here.';

// Where the pictures go, and what each screen is compared with.
async function pictures(b: EngineBuild, t: EngineTask) {
  const screens = b.build.screens?.filter((s) => t.due?.includes(s.id)) ?? [];
  if (!screens.length) return [];
  const dir = shotsDir(b, t.n);
  await mkdir(dir, { recursive: true });
  return [
    `Save the pictures as PNG files in ${dir}, named <screen id>.<state>.<light or dark>.png, as Compare does there. Then review_done finds them. When you cannot bring the app to a state, say there which one and why. The screens:`,
    ...sketchLines(b, t.n, screens),
    ...screens
      .filter((s) => !s.version)
      .map(
        (s) =>
          `- ${s.name} (id ${s.id}, ${APP_VIEW[s.app]}): no sketch, so it only needs its pictures. States: "filled"`,
      ),
  ];
}

// The tasks no earlier review has read.
function newTasks(b: EngineBuild, t: EngineTask) {
  const old = new Set(earlier(b, t).flatMap((s) => s.seen ?? []));
  return b.build.tasks.filter((x) => t.seen?.includes(x.n) && !old.has(x.n));
}

const earlier = (b: EngineBuild, t: EngineTask) =>
  stepsOf(b.build, t.feature, 'review').filter((s) => s !== t && s.out && !s.out.problem);

// Its bugs go to the builder of the group they are in.
function groupLine(b: EngineBuild, t: EngineTask) {
  const own = b.build.features.find((f) => f.id === t.feature)?.tasks ?? [];
  const groups = b.build.tasks.flatMap((x) => (own.includes(x.n) && x.group ? [`"${x.group}"`] : []));
  return groups.length ? ['', `Say for each bug which group of tasks it belongs to: ${groups.join(', ')}.`] : [];
}

async function reviewBrief(b: EngineBuild, t: EngineTask) {
  const feature = featuresOf(b).find((f) => f.id === t.feature);
  const file = featureSpec(b, feature) ?? specFile(b);
  const before = earlier(b, t);
  const bugs = before.at(-1)?.out?.findings ?? [];
  const made = newTasks(b, t);
  const commits = made.flatMap((x) => x.commits).join(', ');
  const again = before.length > 0;
  const first = again
    ? [
        bugs.length
          ? `A review of the feature in ${file} sent back bugs. These bugs were fixed:`
          : `The feature in ${file} was reviewed. This was asked for since, and built:`,
        ...(bugs.length ? bugs : made).map((x) => `- ${x.text}`),
        `Test only this and what it can have broken.${commits ? ` The commits: ${commits}.` : ''} Then call review_done.`,
      ]
    : [
        `Review the finished feature${feature?.name ? ` "${feature.name}"` : ''} in ${file}. You built none of it. ${commits ? `Read these commits: ${commits}. Start with the changes, and read more of a file only where you have a question. Then use` : 'Use'} every action in the real app, also what goes wrong and what must still be there after a restart. Take a picture of each screen in every state, light and dark, and compare it with its sketch.`,
      ];
  return [
    ...first,
    ...(await pictures(b, t)),
    ...appTools(b, again),
    '',
    'Leave out matters of taste, and check that each problem is real. Then:',
    ...RULES,
    ...groupLine(b, t),
    '',
    `Look at the tests in these commits too. ${TESTS} Delete a new test that this rule does not ask for, and write one that is missing yourself.`,
    '',
    `Find everything in this one round. Call review_done with what you fixed, what goes back, what goes on the Board and what the user must decide. ${DONE}`,
  ].join('\n');
}

function recapBrief(b: EngineBuild) {
  const spec = specFile(b);
  const { tasks } = b.build;
  const { findings, unchecked, undecided } = factsOf(b);
  const left = leftTasks(b);
  const parts = featuresOf(b)
    .filter((p) => !p.found?.plan && !p.unplanned)
    .map((p) => {
      const own = tasks.filter((t) => p.tasks.includes(t.n));
      const works = own.flatMap((t) => (t.step === 'done' && t.works ? [t.works] : []));
      const open = own.filter((t) => left.some((l) => l.task === t.n)).map((t) => t.n);
      return `- ${p.id}${p.name ? `, ${p.name}` : ''}: ${own.length - open.length} of ${own.length} tasks done${open.length ? `, not done: ${open.join(', ')}` : ''}. ${works.join(' ')}`;
    });
  const list = (title: string, lines: string[]) => [
    `${title}:`,
    ...(lines.length ? lines : ['None']).map((l) => `- ${l.replace(/^- /, '')}`),
  ];
  return [
    `A build is over. Tell the user what they have now. Read ${specFile(b)} and ${notesPath(spec)} first. ${HANDS_OFF} Then call recap_done.${last('recap_done')}`,
    '',
    ...list('Parts, each with its id', parts),
    ...list(
      'Tasks that are not done',
      left.map((l) => `Task ${l.task}, ${l.title}: ${l.detail}`),
    ),
    ...list(
      'Features that were not started. The user sees this list, so do not repeat it',
      leftFeatures(b).map((f) => `${f.title}: ${f.detail}`),
    ),
    `Check: ${checkText(b)}`,
    ...list('Not checked, as far as is known. Add what the notes say was not tried', unchecked),
    ...list('What the user has to decide. The user sees this list, so do not repeat it', undecided),
    ...list(
      'Problems nobody fixed. The user sees this list, so do not repeat it',
      findings.map((f) => f.text),
    ),
  ].join('\n');
}

// Time left at night: it works out one idea, and nothing is built from it before the user has looked.
function lookBrief(b: EngineBuild) {
  const { until, more } = b.build;
  const outs = b.build.steps?.flatMap((t) => (t.kind === 'look' && t.out) || []) ?? [];
  const list = (title: string, lines: string[]) => (lines.length ? ['', title, ...lines.map((l) => `- ${l}`)] : []);
  return [
    `Every task of a build is built${until ? `, and there is time until ${hhmm(until)}` : ''}. Take the task in Unrefined that helps the user most, or a problem you saw yourself in the app. Read the code and work it out: what it does, what happens when something goes wrong, what is left out, and a sketch if it has a screen. Add the questions only the user can answer, each with your suggestion. Save it on the task and leave it in Unrefined. Change no code. Call look_done, and Mekk starts the next one while there is time.`,
    '',
    `The project is ${b.home}. Find its tasks and save yours with the board tool: the column "ideas" is Unrefined. ${READ_SKETCH_GUIDE}`,
    ...list('The user said what to look for:', more ? [more] : []),
    ...list(
      'Worked out already, so leave these alone:',
      outs.flatMap((o) => o.idea ?? []),
    ),
    ...list(
      'Looked at before, so look somewhere else:',
      outs.flatMap((o) => o.tried ?? []),
    ),
  ].join('\n');
}

export async function stepBrief(b: EngineBuild, n: number) {
  const t = b.build.steps?.find((s) => s.n === n);
  if (t?.kind === 'plan') return planBrief(b, t);
  if (t?.kind === 'review') return reviewBrief(b, t);
  if (t?.kind === 'recap') return recapBrief(b);
  if (t?.kind === 'look') return lookBrief(b);
  throw new Error(`the build has no step ${n} with an agent`);
}
