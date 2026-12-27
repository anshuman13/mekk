import { existsSync, rmSync } from 'node:fs';
import path from 'node:path';
import {
  builtFile,
  APP_VIEW,
  DESIGN_THEMES,
  designDir,
  versionPath,
  type ComparedScreen,
  type DesignTheme,
  type ComparePicture,
} from '../../../../../shared/build/design.js';
import { readSketch, stateNamed, statesOf, type SketchState } from '../../../../../shared/build/sketchStates.js';
import type { StepReport } from '../../../agent/types.js';
import { onDisk } from '../../../workspace/mekk.js';
import { keepBuilt, lookAt, readState, readVersion } from '../design/designFiles.js';
import type { EngineBuild } from './runner.js';
import type { EngineScreen } from './types.js';
import { folderOf, treeOf } from './lane/trees.js';

// The screens of a design, each with the version you approved and the tasks that change it.
export function designScreens(home: string, design?: string, tasks: { n: number; screens: string[] }[] = []) {
  const state = design ? readState(home, design) : null;
  return state?.list.screens.map(({ id, name, app, change, why }): EngineScreen => {
    const version = state.approved[id];
    const drawn = state.versions.find((v) => v.screen === id && v.version === version)?.states;
    return {
      id,
      name,
      app,
      change,
      why,
      ...(version && { version }),
      states: drawn?.length ? drawn : ['filled'],
      tasks: tasks.flatMap((t) => (t.screens.some((s) => s.toLowerCase() === name.toLowerCase()) ? [t.n] : [])),
    };
  });
}

// The real pictures an agent hands in. They are copied into the design's `built` folder, where the apps read them, so an
// agent's own file can change or go.

// Where the agent of this task or step saves its pictures. Outside git, and nobody else's.
export const shotsDir = (b: EngineBuild, n: number) =>
  path.join(onDisk(path.join(b.home, designDir(b.design ?? ''))), 'shots', `${b.id.slice(0, 4)}-${n}`);

export const dropShots = (b: EngineBuild, n: number) =>
  b.design && rmSync(shotsDir(b, n), { recursive: true, force: true });

export const screensOf = (b: EngineBuild, task: number) =>
  (b.build.screens ?? []).filter((s) => s.tasks.includes(task));

// Every state of the screen's sketch. One without a sketch, or with a drawing from before sketches, has some of the four.
export function statesOfScreen(b: EngineBuild, s: EngineScreen): SketchState[] {
  const got = s.version && readVersion(b.home, b.design ?? '', s.id, s.version);
  const sketch = got && 'data' in got ? readSketch(got.data.toString('utf8')) : null;
  return sketch ? statesOf(sketch) : s.states.map((kind) => ({ name: kind, slug: kind, kind }));
}

// The screens with a sketch, each with where its pictures are, all its states by name and, in the folder of Mekk's own
// apps, the command that compares one of them.
export function sketchLines(b: EngineBuild, n: number, screens: EngineScreen[]) {
  const own = existsSync(path.join(b.cwd, 'scripts/apps.ts'));
  return screens
    .filter((s) => s.version)
    .map((s) => {
      const names = statesOfScreen(b, s).map((x) => `"${x.name}"`);
      const file = onDisk(path.join(b.home, versionPath(b.design ?? '', s.id, s.version ?? 1)));
      const command = own && existsSync(file);
      const compare = command
        ? `. Compare one state with \`bun scripts/apps.ts compare ${file} --state ${names[0]} --out ${shotsDir(b, n)}\``
        : '';
      return `- ${s.name} (id ${s.id}, ${APP_VIEW[s.app]}): ${lookAt(b.home, b.design ?? '', s.id, s.version ?? 1)}. States: ${names.join(', ')}${compare}`;
    });
}

type Taken = { state: string; theme: DesignTheme; file: string };

// The pictures Compare left in the step's folder.
function inFolder(b: EngineBuild, n: number, screen: string, states: SketchState[]): Taken[] {
  const all = states.flatMap(({ slug }) =>
    DESIGN_THEMES.map((theme) => ({
      state: slug,
      theme,
      file: path.join(shotsDir(b, n), `${screen}.${slug}.${theme}.png`),
    })),
  );
  return all.filter((p) => existsSync(p.file));
}

function keep(b: EngineBuild, n: number, screen: string, pictures: Taken[], states: SketchState[]) {
  const folders = [folderOf(b, n), treeOf(b, n)?.dir ?? b.cwd, b.cwd, b.home];
  const bad: string[] = [];
  const unknown: string[] = [];
  const kept = pictures.flatMap(({ state: said, theme, file }) => {
    const state = stateNamed(states, said);
    if (!state) {
      unknown.push(said);
      return [];
    }
    const name = builtFile(screen, state.kind ?? state.slug, theme);
    if (keepBuilt(b.home, b.design ?? '', path.resolve(folderOf(b, n), file), folders, name))
      return [{ state, theme, file: name }];
    bad.push(file);
    return [];
  });
  return { kept, bad, unknown };
}

const NO_PICTURE = (files: string[]) =>
  `Not taken: ${files.join(', ')} is no PNG inside the project, or it does not exist. Save it in the folder you were given and call this again.`;

// What the agent is told when the pictures cannot be used, or the pictures.
export function takeCompared(b: EngineBuild, n: number, r: Extract<StepReport, { kind: 'review' }>) {
  const due = b.build.steps?.find((t) => t.n === n)?.due ?? [];
  const wrong: string[] = [];
  const screens = due.flatMap((id): ComparedScreen[] => {
    const s = b.build.screens?.find((x) => x.id === id);
    const got = r.screens.find((x) => x.id === id);
    if (!s || !got) {
      wrong.push(`${id} has no entry`);
      return [];
    }
    const states = statesOfScreen(b, s);
    const pictures = [...inFolder(b, n, id, states), ...(got.pictures ?? [])];
    const { kept, bad, unknown } = keep(b, n, id, pictures, states);
    if (bad.length) wrong.push(NO_PICTURE(bad));
    if (unknown.length)
      wrong.push(`${id} has no state ${unknown.join(', ')}, it has: ${states.map((x) => x.name).join(', ')}`);
    const shots = states.flatMap((state) => DESIGN_THEMES.map((theme) => ({ state, theme })));
    const missing = shots.filter((x) => !kept.some((k) => k.state === x.state && k.theme === x.theme));
    const problem = got.problem?.trim();
    if (missing.length && !problem && !bad.length && !unknown.length)
      wrong.push(
        `${id} has no picture of ${missing.map((m) => `${m.state.name} in ${m.theme}`).join(', ')}: take it, or say in "problem" which states and why not`,
      );
    // The apps show the four states of a design.
    const shown = new Map(
      kept.flatMap(({ state: { kind }, theme, file }): [string, ComparePicture][] =>
        kind ? [[file, { state: kind, theme, file }]] : [],
      ),
    );
    return [
      {
        id,
        pictures: [...shown.values()],
        differences: [],
        ...(missing.length && problem && { problem }),
      },
    ];
  });
  return wrong.length
    ? `Not finished yet. ${wrong.join('. ')}. Then call review_done again with every screen.`
    : screens;
}
