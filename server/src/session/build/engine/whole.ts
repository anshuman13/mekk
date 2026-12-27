import { readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { decidedIn, featureTasks, tickNext, withOneTask } from '../../../../../shared/build/featureFile.js';
import type { PlanSubtask } from '../../../../../shared/build/plan/plan.js';
import type { BuildFeature, BuildView } from '../../../../../shared/protocol.js';
import { taskTexts } from '../../../../../shared/build/taskPart.js';
import { onDisk } from '../../../workspace/mekk.js';
import type { EngineBuild } from './runner.js';
import { wholeOf } from './features.js';
import type { EngineFeature } from './types.js';

export const specFile = (b: Pick<EngineBuild, 'cwd' | 'spec'>) => onDisk(path.resolve(b.cwd, b.spec));

// What you agreed on for the feature.
export const featureSpec = (b: Pick<EngineBuild, 'home'>, f?: EngineFeature) =>
  f?.spec && onDisk(path.resolve(b.home, f.spec));

// A feature with a file of its own is one task of the build, or one for each group of its tasks. Its agent follows the tasks listed in that file and ticks
// them, and the ticks say how far it is.

// Its file with at least one task in it, also when it was small enough to go without a planning.
export async function readyFile(b: EngineBuild, f: EngineFeature) {
  const file = featureSpec(b, f) as string;
  const text = await readFile(file, 'utf8');
  const next = withOneTask(text, f.name);
  if (next !== text) await writeFile(file, next);
  return file;
}

const groupOf = (b: EngineBuild, n: number) => b.build.tasks[n - 1].group;

// The task it is at, none when all are ticked.
export async function taskAt(b: EngineBuild, n: number, f: EngineFeature) {
  const open = featureTasks(await readFile(await readyFile(b, f), 'utf8'), groupOf(b, n)).find((t) => !t.done);
  return open ? `"${open.name}"` : '';
}

// Where its agent is once it says that a task is finished. One it did not tick itself is ticked here.
// place: how many are done. fresh: there is one that was not done before. next: the name of the one that follows.
export async function progress(b: EngineBuild, n: number, f: EngineFeature) {
  const file = await readyFile(b, f);
  const group = groupOf(b, n);
  const before = Math.max(0, ...(b.build.tasks[n - 1].ticked ?? []));
  let text = await readFile(file, 'utf8');
  const count = () => featureTasks(text, group).filter((t) => t.done).length;
  if (count() <= before) {
    const ticked = tickNext(text, group);
    if (ticked !== text) await writeFile(file, ticked);
    text = ticked;
  }
  const all = featureTasks(text, group);
  const fresh = count() > before;
  return {
    place: count(),
    fresh,
    name: (fresh && all.filter((t) => t.done).at(-1)?.name) || `Finish ${f.name}`,
    next: all.find((t) => !t.done)?.name,
  };
}

// The pieces of a task from its lines in the spec, as an older build has them.
const ticked = (b: EngineBuild, n: number, pieces: PlanSubtask[]) => {
  const t = b.build.tasks[n - 1];
  return pieces.map((s, i) => ({ ...s, done: t.step === 'done' || Boolean(t.ticked?.includes(i + 1)) }));
};

// A feature that one agent builds whole has them in its own file, which the agent ticks.
async function partsOf(b: EngineBuild, n: number) {
  const f = wholeOf(b.build, n);
  const file = f && featureSpec(b, f);
  const group = groupOf(b, n);
  const all = file ? featureTasks(await readFile(file, 'utf8').catch(() => ''), group) : [];
  // One with a single task is that task, but a group has a name of its own.
  return group || all.length > 1 ? all.map(({ name, done }) => ({ name, done, what: '' })) : [];
}

async function decided(b: EngineBuild, part: BuildFeature) {
  const f = part.whole && b.build.features.find((x) => x.id === part.id);
  const file = f && featureSpec(b, f);
  const all = file ? decidedIn(await readFile(file, 'utf8').catch(() => '')) : [];
  return { ...part, ...(all.length && { decided: all }) };
}

// The build as the apps show it, with what the spec and the files of the features say about each task and feature.
export async function withFiles(b: EngineBuild, view: BuildView): Promise<BuildView> {
  const [tasks, parts] = await Promise.all([
    withTexts(b, view.tasks),
    Promise.all(view.parts.map((p) => decided(b, p))),
  ]);
  return { ...view, tasks, parts };
}

async function withTexts<T extends { n: number }>(b: EngineBuild, tasks: T[]) {
  const texts = taskTexts(await readFile(specFile(b), 'utf8').catch(() => ''));
  return Promise.all(
    tasks.map(async (t) => {
      const { subtasks, ...text } = texts[t.n - 1] ?? {};
      const own = subtasks ? ticked(b, t.n, subtasks) : await partsOf(b, t.n);
      return { ...t, ...text, ...(own?.length && { subtasks: own }) };
    }),
  );
}
