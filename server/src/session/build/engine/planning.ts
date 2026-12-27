import { featureSpec } from './whole.js';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { designDir, designMeta, versionPath, type DesignScreen } from '../../../../../shared/build/design.js';
import {
  featureGroups,
  featureSketches,
  featureTasks,
  type FeatureSketch,
} from '../../../../../shared/build/featureFile.js';
import { readSketch } from '../../../../../shared/build/sketchStates.js';
import { CHECK, sketchSkill } from '../../../guides/guides.js';
import { onDisk } from '../../../workspace/mekk.js';
import { keepVersion, passed, readState, readVersion, writeState, type SavedDesign } from '../design/designFiles.js';
import type { EngineBuild } from './runner.js';
import { TESTS } from './brief.js';
import { settledBrief } from './settled.js';
import type { EngineTask, PlannedScreen, StepOut } from './types.js';

// The planning of a feature: when it starts, an agent of its own writes its file from what you agreed on and from the code
// as it is then, and sketches its screens.

const featureOf = (b: EngineBuild, step: number) => {
  const id = b.build.steps?.find((t) => t.n === step)?.feature;
  return b.build.features.find((f) => f.id === id);
};

const textOf = (file: string) => {
  try {
    return readFileSync(file, 'utf8');
  } catch {
    return '';
  }
};

// The design the sketches of a build go in: its own, or one named after the folder of its files.
export const designOf = (b: EngineBuild) => b.design ?? path.basename(path.dirname(b.spec));

type Read = { sketch: FeatureSketch; data: Buffer; at: number };

function readOne(b: EngineBuild, slug: string, sketch: FeatureSketch): Read | string {
  const { screen, version, app, name } = sketch;
  const file = onDisk(path.join(b.home, versionPath(slug, screen, version)));
  if (sketch.slug !== slug) return `the sketch of "${name}" belongs in ${onDisk(path.join(b.home, designDir(slug)))}`;
  if (name.includes(',')) return `the name "${name}" has a comma: leave it out`;
  const got = readVersion(b.home, slug, screen, version);
  if ('problem' in got) return `${file} does not exist`;
  const drawn = readSketch(got.data.toString('utf8'));
  if (!drawn) return `${file} is not a sketch`;
  if (drawn.app !== app)
    return `"${name}" is a ${app} screen in the feature file, and its sketch is for the ${drawn.app}`;
  if (!passed(b.home, slug, screen, version, got.data)) return `${file} is not checked. Run \`${CHECK} ${file}\``;
  return { sketch, ...got };
}

const newState = (title: string): SavedDesign => ({
  run: 'plan',
  list: { title, screens: [] },
  listed: true,
  reason: '',
  draw: [],
  versions: [],
  before: {},
  approved: {},
  unseen: [],
  notes: [],
  rounds: 0,
  pictures: {},
});

// The apps show the sketches of a build from its design, so what the planning drew is added there. A sketch follows what
// you agreed on, so nobody has to approve it.
function keep(b: EngineBuild, slug: string, all: Read[]): PlannedScreen[] {
  const state = readState(b.home, slug) ?? newState(b.title);
  const planned = all.map(({ sketch, data, at }): PlannedScreen => {
    const { screen: id, version, name, app } = sketch;
    const old = state.list.screens.find((s) => s.id === id);
    const screen: DesignScreen = { ...(old ?? { change: 'new', why: '' }), id, name, app };
    const meta = designMeta(data.toString('utf8'));
    const others = state.versions.filter((v) => v.screen !== id || v.version !== version);
    keepVersion(b.home, slug, id, version, data);
    state.list.screens = [...state.list.screens.filter((s) => s.id !== id), screen];
    state.versions = [...others, { screen: id, version, at, ...meta }].sort((x, y) => x.version - y.version);
    state.draw = [...new Set([...state.draw, id])];
    state.approved[id] = version;
    const { change, why } = screen;
    return { id, name, app, change, why, version, states: meta.states.length ? meta.states : ['filled'] };
  });
  writeState(b.home, slug, state);
  return planned;
}

// The screens the planning sketched, or what its agent has to correct first.
export function takePlanned(b: EngineBuild, step: number): string | StepOut {
  const f = featureOf(b, step);
  const file = f && featureSpec(b, f);
  if (!file) return 'Not taken: the build has no such feature.';
  const text = textOf(file);
  const again = (why: string) => `Not taken: ${why}. Correct it and call plan_done again.`;
  if (!featureTasks(text).length) return again(`${file} has no line such as "- [ ] The button" under "## Tasks"`);
  if (featureTasks(text).some((t) => t.done)) return again('a task is ticked, and nothing is built yet');
  const named = featureSketches(text);
  if ('problem' in named) return again(`this line under "## Sketches" cannot be read: ${named.problem}`);
  const grouped = featureGroups(text);
  if ('problem' in grouped) return again(grouped.problem);
  const groups = grouped.groups.length ? { groups: grouped.groups } : {};
  if (!named.sketches.length) return groups;
  const slug = designOf(b);
  const all = named.sketches.map((s) => readOne(b, slug, s));
  const wrong = all.filter((s) => typeof s === 'string');
  if (wrong.length) return again(wrong.join('. '));
  return { screens: keep(b, slug, all as Read[]), ...groups };
}

// The headings are what Mekk reads back, so they stand here as they have to be.
const form = (sketch: string) => [
  'Use these headings after what the user agreed on, and leave out Sketches when there are none:',
  '## Decided',
  '- It sits below the total, because that is where people look at what they paid.',
  '## Sketches',
  `- Order page (desktop): ${sketch}`,
  '## Tasks',
  '- [ ] The button on the order page. `OrderActions.tsx`, with the existing `ConfirmButton`.',
  '',
  'With groups the tasks look like this:',
  '## Tasks',
  '### The server',
  '- [ ] The refund rule. `canRefund` in `orders.ts`, beside `canCancel`. Test: no refund after 30 days, in `orders.test.ts`.',
  '### The order page',
  'After: The server',
  '- [ ] The button on the order page. `OrderActions.tsx`, with the existing `ConfirmButton`.',
];

export function planBrief(b: EngineBuild, t: EngineTask) {
  const f = b.build.features.find((x) => x.id === t.feature);
  const file = f && featureSpec(b, f);
  if (!file) throw new Error(`the build has no file for the feature ${t.feature}`);
  const sketch = onDisk(path.join(b.home, versionPath(designOf(b), 'order-page', 1)));
  return [
    `Get the feature "${f.name}" ready to build. The user agreed on this:`,
    '',
    textOf(file).trim(),
    '',
    `Read the code it changes in ${b.cwd}, as it is now. Then write ${file}:`,
    '- what the user agreed on, whole',
    '- what you decided yourself, with the reason',
    '- the tasks, as few as you can, in order. For each: what to build, the files to change, and the functions and parts to reuse by their real names. In a long file, name the function where the change goes',
    '- the test a task needs, only where one is needed: what it proves and the test file it goes in',
    '',
    TESTS,
    '',
    'One builder builds all tasks in one chat. Only when a feature is too much for that, put its tasks in groups, as few as you can, and each group gets a builder of its own:',
    '- tasks that touch the same code stay in one group',
    '- what several groups need, such as answers of the server, shared words and rules, goes in the first one',
    '- a group that needs another one says so with "After:", and stands below it',
    '',
    ...form(sketch),
    '',
    'Sketch each screen that is new or gets another layout, with the sketching skill below and all its steps. The rough sketch shows what the user wants. Improve on it where you can.',
    '',
    `Decide what is open yourself and go with what is best for the user. Ask with task_blocked only when a wrong choice could lose data or can't be undone.${settledBrief(f.settled)}`,
    '',
    'Change no code. Call plan_done when the file is ready.',
    '',
    '<sketching-skill>',
    sketchSkill(),
    '</sketching-skill>',
  ].join('\n');
}
