// Compare: puts the drawing of a screen beside what its app shows now, in light and dark, one state at a time, and all
// states so far on one overview.
import { existsSync, mkdirSync, mkdtempSync, readFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { parseArgs } from 'node:util';
import { DESIGN_THEMES, designMeta, type DesignApp, type DesignTheme } from '../../shared/build/design';
import { readSketch, type SketchState, stateNamed, statesOf } from '../../shared/build/sketchStates';
import { isDrawn, pageOf } from '../../server/src/sketch/pictures';
import { deviceOf, drawn, SIZES, webPicture } from './drawing';
import { type Driven, driven, rest } from './drive';
import { adb, serialOf } from './emulator';
import { macBridge } from './mac';
import { isAlive } from './processes';
import { type Launched, load } from './state';
import type { App } from './steps';
import { Usage } from './usage';

export const USAGE = `usage: apps.ts compare [<drawing>] [--mac <drawing>] [--phone <drawing>] [--state "<name>"] [--out <folder>]
  puts the drawing beside the screen that shows, in light and dark: a sketch with the app it is for, an older drawing
  with each app that runs, or each app with its own
  --state is a state of the drawing by its name (Filled), and drive brings the app to the same one first
  --out keeps the pictures there as <screen>.<state>.<theme>.png, with <screen>.overview.png of all states so far`;

type Drawing = { file: string; html: string; apps: App[]; states: SketchState[]; state: SketchState };
type Cell = { label: string; file: string };
const APPS = ['mac', 'phone'] as const;
const APP_OF: Record<DesignApp, App> = { desktop: 'mac', phone: 'phone' };

function options(args: string[]) {
  try {
    const text = { type: 'string' } as const;
    const { values, positionals } = parseArgs({
      args,
      allowPositionals: true,
      options: { mac: text, phone: text, out: text, state: { ...text, default: 'Filled' } },
    });
    const own = values.mac ?? values.phone;
    if (positionals.length > 1 || (positionals.length && own)) throw new Error('one drawing, or one for each app');
    if (!positionals.length && !own) throw new Error('no drawing');
    return { both: positionals[0], mac: values.mac, phone: values.phone, state: values.state, out: values.out };
  } catch (e) {
    throw new Usage((e as Error).message);
  }
}

export const screenOf = (file: string) => path.basename(file).replace(/(\.v\d+)?\.(?:html|sketch\.json)$/, '');

// The states a drawing has. One from before sketches has some of the four.
export function statesIn(text: string): SketchState[] {
  const sketch = readSketch(text);
  if (sketch) return statesOf(sketch);
  return designMeta(text).states.map((kind) => ({ name: kind, slug: kind, kind }));
}

export function pickState(file: string, states: SketchState[], said: string): SketchState {
  const state = stateNamed(states, said);
  if (state) return state;
  throw new Error(`${file} has no state "${said}", it has: ${states.map((s) => `"${s.name}"`).join(', ')}`);
}

// The app a sketch is for. An older drawing does not say.
export function appOf(text: string): App | undefined {
  const app = readSketch(text)?.app;
  return app && APP_OF[app];
}

// The drawing one app is compared with, none when it is for the other app or its app does not run.
function drawingFor(app: App, o: ReturnType<typeof options>, launched: Launched) {
  const named = o[app] ?? o.both;
  if (!named) return undefined;
  const file = path.resolve(named);
  if (!existsSync(file)) throw new Error(`no drawing ${file}`);
  const text = readFileSync(file, 'utf8');
  const only = appOf(text);
  if (o[app] && only && only !== app) throw new Error(`${file} is a sketch for the ${only} app`);
  const goes = o[app] || (only ? only === app : launched[app]);
  return goes ? { file, text } : undefined;
}

// Each drawing once, with the apps it is compared with.
async function drawings(o: ReturnType<typeof options>, launched: Launched): Promise<Drawing[]> {
  const found = new Map<string, Drawing>();
  for (const app of APPS) {
    const { file, text } = drawingFor(app, o, launched) ?? {};
    if (!file || !text) continue;
    const same = found.get(file);
    if (same) {
      same.apps.push(app);
      continue;
    }
    const states = statesIn(text);
    const state = pickState(file, states, o.state);
    const html = isDrawn(file) ? await pageOf(file) : text;
    found.set(file, { file, html, apps: [app], states, state });
  }
  if (!found.size) throw new Error('no app runs, start them with: bun scripts/apps.ts launch');
  return [...found.values()];
}

const themeOf = async (on: Driven) => {
  if (on.app === 'phone') return on.bridge('theme');
  return JSON.parse(await on.bridge('state')).dark ? 'dark' : 'light';
};

async function shoot(on: Driven, launched: Launched, file: string) {
  if (on.app === 'mac') return on.bridge('shot', file);
  if (!launched.emulator) throw new Error('no emulator runs');
  const serial = serialOf(launched.emulator.port);
  const there = '/data/local/tmp/compare.png';
  await adb(serial, ['shell', 'screencap', '-p', there]);
  await adb(serial, ['pull', there, file]);
  return adb(serial, ['shell', 'rm', there]);
}

// Gives the Mac window the size of the sketch, and answers with what puts the old one back.
export async function sized(on: Pick<Driven, 'app' | 'bridge'>): Promise<() => Promise<unknown>> {
  if (on.app !== 'mac') return async () => undefined;
  const { width, height } = JSON.parse(await on.bridge('state')).window;
  const { desktop } = SIZES;
  await on.bridge('window', `size ${desktop.width} ${desktop.height}`);
  return () => on.bridge('window', `size ${width} ${height}`);
}

// The app's pictures in both themes, and what its screen still waited for. Its own theme and size are back afterwards.
async function shots(on: Driven, launched: Launched, fileOf: (theme: DesignTheme) => string) {
  const unrest = new Set<string>();
  const before = await themeOf(on);
  const back = await sized(on);
  try {
    for (const theme of DESIGN_THEMES) {
      await on.bridge('theme', theme);
      const waits = await rest(on, false);
      if (waits) unrest.add(`${on.app}: not at rest: ${waits}`);
      await shoot(on, launched, fileOf(theme));
    }
  } finally {
    await on.bridge('theme', before).finally(back);
  }
  return [...unrest];
}

// A PNG has its width and height at a fixed place.
function heightAt(width: number, png: Buffer): number {
  return Math.round((png.readUInt32BE(20) * width) / png.readUInt32BE(16));
}

const escaped = (s: string) => s.replaceAll('&', '&amp;').replaceAll('<', '&lt;');

type Grid = { columns: number; width: number };

// The sheet without the Mac app: the same grid as a web page.
async function webSheet(cells: Cell[], { columns, width }: Grid, out: string) {
  const [gap, label] = [16, 40];
  const pictures = cells.map((c) => ({ ...c, png: readFileSync(c.file) }));
  const row = Math.max(...pictures.map((p) => heightAt(width, p.png))) + label;
  const figures = pictures.map(
    (p) =>
      `<div><p>${escaped(p.label)}</p><img width="${width}" src="data:image/png;base64,${p.png.toString('base64')}"></div>`,
  );
  const css = `body{margin:0;padding:${gap}px;background:#787878;color:#fff;font:20px sans-serif;display:grid;gap:${gap}px;grid-template-columns:repeat(${columns},${width}px);grid-auto-rows:${row}px}p{margin:0;height:${label}px;line-height:${label}px}img{display:block}`;
  const size = {
    width: columns * (width + gap) + gap,
    height: Math.ceil(cells.length / columns) * (row + gap) + gap,
  };
  await webPicture(`<!doctype html><meta charset="utf-8"><style>${css}</style>${figures.join('')}`, size, out);
}

async function sheet(launched: Launched, cells: Cell[], grid: Grid, out: string) {
  const { mac } = launched;
  if (!mac || !isAlive(mac)) return webSheet(cells, grid, out);
  const lines = cells.map((c) => `${c.label}\t${c.file}`);
  return macBridge(mac.bridge, 'sheet', [out, `${grid.columns} ${grid.width}`, ...lines].join('\n'));
}

const nameOf = (file: string) => path.basename(file).replace(/\.(?:html|sketch\.json)$/, '');

async function pictureOf({ html, file, apps }: Drawing, state: SketchState, theme: DesignTheme): Promise<Cell> {
  const device = deviceOf(file) ?? (apps.includes('mac') ? 'desktop' : 'phone');
  return {
    label: `${nameOf(file)}, ${state.name}, ${theme}`,
    file: await drawn(html, { device, state: state.slug, theme }),
  };
}

// The states that have both pictures in the folder, in the order of the sketch.
export const takenIn = (states: SketchState[], fileOf: (state: SketchState, theme: DesignTheme) => string) =>
  states.filter((s) => DESIGN_THEMES.every((theme) => existsSync(fileOf(s, theme))));

export async function compareWord(args: string[]): Promise<string> {
  const asked = options(args);
  const launched = load();
  const all = await drawings(asked, launched);
  const work = all.flatMap((drawing) => drawing.apps.map((app) => ({ drawing, on: driven(launched, app) })));
  const dir = asked.out ? path.resolve(asked.out) : mkdtempSync(path.join(os.tmpdir(), 'agentview-compare-'));
  mkdirSync(dir, { recursive: true });
  const done = await Promise.all(
    work.map(async ({ drawing, on }) => {
      const { app } = on;
      // One drawing for both apps has a picture of each.
      const name = `${screenOf(drawing.file)}${drawing.apps.length > 1 ? `.${app}` : ''}`;
      const fileOf = (s: SketchState, theme: DesignTheme) => path.join(dir, `${name}.${s.slug}.${theme}.png`);
      const row = (s: SketchState) =>
        Promise.all(
          DESIGN_THEMES.map(async (theme) => [
            await pictureOf(drawing, s, theme),
            { label: `${app} app, ${s.name}, ${theme}`, file: fileOf(s, theme) },
          ]),
        ).then((cells) => cells.flat());
      const { state } = drawing;
      const [unrest, cells] = await Promise.all([shots(on, launched, (theme) => fileOf(state, theme)), row(state)]);
      return { app, name, drawing, unrest, cells, row, fileOf };
    }),
  );
  const lines: string[] = [];
  for (const { app, name, drawing, unrest, cells, row, fileOf } of done) {
    // A phone's picture is more than twice as high as wide.
    const width = app === 'phone' ? 700 : 1400;
    // A row for each theme: the drawing, then the app.
    const one = path.join(dir, `${name}.${drawing.state.slug}.sheet.png`);
    await sheet(launched, cells, { columns: 2, width }, one);
    const taken = takenIn(drawing.states, fileOf);
    const overview = path.join(dir, `${name}.overview.png`);
    // A row for each state.
    const rows = (await Promise.all(taken.map(row))).flat();
    await sheet(launched, rows, { columns: 4, width: width / 2 }, overview);
    const left = drawing.states.filter((s) => !taken.includes(s)).map((s) => `"${s.name}"`);
    lines.push(
      `${app} sheet ${one}`,
      ...cells.map((c) => `${c.label}: ${c.file}`),
      `${app} overview ${overview}, ${taken.length} of ${drawing.states.length} states${left.length ? `, without ${left.join(', ')}` : ''}`,
      ...unrest,
    );
  }
  return lines.join('\n');
}
