import { createHash, randomUUID } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { mkdir, readFile, readdir, rename, rm, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { SKETCH_FILE, sketchTitle } from '../../../shared/text/sketches.js';
import { sketchPage } from '../../../shared/build/sketchPage.js';
import { stateKinds, stateSlug, type SketchFile } from '../../../shared/build/sketchStates.js';

// The pictures of a `.sketch.json`, drawn on this Mac with the real parts: desktop/sketch checks every sketch and draws
// one for the desktop, android/sketch draws one for the phone. They are kept in `.pictures/<name>` beside the file until
// it changes.

const REPO = path.resolve(import.meta.dir, '../../..');
const DESKTOP = path.join(REPO, 'desktop');
const JAVA = '/opt/homebrew/opt/openjdk@17/libexec/openjdk.jdk/Contents/Home';
const SDK = '/opt/homebrew/share/android-commandlinetools';
const THEMES = ['light', 'dark'];

export const isDrawn = (file: string) => file.endsWith(SKETCH_FILE);

async function run(cmd: string[], cwd: string) {
  const p = Bun.spawn(cmd, {
    cwd,
    // biome-ignore lint/style/noProcessEnv: the compilers inherit the environment
    env: { JAVA_HOME: JAVA, ANDROID_HOME: SDK, ...process.env },
    stdout: 'pipe',
    stderr: 'pipe',
  });
  const [out, err, code] = await Promise.all([new Response(p.stdout).text(), new Response(p.stderr).text(), p.exited]);
  if (code !== 0) throw new Error((err.trim() || out.trim() || `${cmd[0]} ended with ${code}`).slice(-2000));
}

async function draw(file: string, folder: string) {
  await run(['./env.sh', 'cargo', 'build', '-q', '-p', 'sketch', '--features', 'picture'], DESKTOP);
  await run([path.join(DESKTOP, 'target/debug/sketch'), file, folder], DESKTOP);
  const sketch = JSON.parse(await readFile(file, 'utf8')) as SketchFile;
  if (sketch.app === 'phone') {
    const test = [':sketch:testDebugUnitTest', '--tests', '*PictureTest'];
    await run(['./gradlew', '-q', ...test, `-Psketch=${file}`, `-PsketchOut=${folder}`], path.join(REPO, 'android'));
  }
}

const nameOf = (file: string) => sketchTitle(path.basename(file));
export const picturesDir = (file: string) => path.join(path.dirname(file), '.pictures', nameOf(file));

const hashOf = (text: Buffer) => createHash('sha256').update(text).digest('hex');

// Whether this sketch passed the check and has its pictures.
export function isChecked(file: string, text: Buffer) {
  try {
    return readFileSync(path.join(picturesDir(file), 'of'), 'utf8') === hashOf(text);
  } catch {
    return false;
  }
}

async function fresh(file: string, text: Buffer) {
  const hash = hashOf(text);
  const dir = picturesDir(file);
  if ((await readFile(path.join(dir, 'of'), 'utf8').catch(() => '')) === hash) return dir;
  const made = `${dir}.${randomUUID()}`;
  await mkdir(made, { recursive: true });
  try {
    // A copy, so that an edit while it is drawn does not end up under the wrong hash.
    const copy = path.join(made, path.basename(file));
    await writeFile(copy, text);
    await draw(copy, made);
    await rm(copy);
    await writeFile(path.join(made, 'of'), hash);
    await rm(dir, { recursive: true, force: true });
    await rename(made, dir);
  } finally {
    await rm(made, { recursive: true, force: true });
  }
  return dir;
}

// One at a time, since each needs a compiler and a graphics card.
let last: Promise<unknown> = Promise.resolve();

// Draws the pictures when the sketch changed since the last time, and gives their folder.
function drawn(file: string, text: Buffer) {
  const next = last.then(() => fresh(file, text));
  last = next.catch(() => undefined);
  return next;
}

// In the order of the sketch, light before dark.
export async function picturesOf(file: string, text: Buffer) {
  const dir = await drawn(file, text);
  const sketch = JSON.parse(text.toString('utf8')) as SketchFile;
  const names = ['Filled', ...(sketch.states ?? []).map((s) => s.name)];
  const there = await readdir(dir);
  const pictures = names
    .flatMap((name) => THEMES.map((theme) => ({ state: stateSlug(name), theme })))
    .map((p) => ({ ...p, file: `${p.state}-${p.theme}.png` }))
    .filter((p) => there.includes(p.file))
    .map((p) => ({ ...p, file: path.join(dir, p.file) }));
  return { sketch, pictures };
}

// What a sketch looks like, as a page. data: its text when it is not what the file has now.
export async function pageOf(file: string, data?: Buffer) {
  const text = data ?? (isDrawn(file) ? await readFile(file).catch(() => null) : null);
  if (!text) throw new Error('Sketch not found');
  const { sketch, pictures } = await picturesOf(file, text);
  return sketchPage(
    sketch.app,
    stateKinds(sketch),
    await Promise.all(pictures.map(async (p) => ({ ...p, png: await readFile(p.file) }))),
  );
}
