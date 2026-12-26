import { SKETCH_FILE } from '../text/sketches.js';
import { Broken, KEBAB, fields, kebab, oneOf, words } from './fields.js';
import { readSketch, stateKinds } from './sketchStates.js';

// The design step of a build: which screens it changes, the path that follows from them, the files of a design and
// what the agent is told in each turn. The server keeps the state, both apps show it.

export type DesignApp = 'desktop' | 'phone';
export type ScreenChange = 'new' | 'layout' | 'small';
export type DesignPath = 'design' | 'picture' | 'none';
export type DesignScreen = {
  id: string;
  name: string;
  app: DesignApp;
  change: ScreenChange;
  why: string;
  // A screen that exists and that this one should look like. image: the path of its picture.
  reference?: { name: string; image: string };
};
export type ScreenList = { title: string; screens: DesignScreen[] };

export const DESIGN_STATES = ['filled', 'empty', 'loading', 'failed'] as const;
export type DesignState = (typeof DESIGN_STATES)[number];
export const DESIGN_THEMES = ['light', 'dark'] as const;
export type DesignTheme = (typeof DESIGN_THEMES)[number];

// x and y are percent of the picture, from its top left.
export type ComparePicture = { state: DesignState; theme: DesignTheme; file: string };
export type CompareDifference = { state: DesignState; x: number; y: number; text: string };
export type ComparedScreen = {
  id: string;
  pictures: ComparePicture[];
  differences: CompareDifference[];
  // Why pictures are missing.
  problem?: string;
};
export type Comparison = { screens: ComparedScreen[] };

// A note pinned on a version. under: the text of the element at that spot. view: the ids of what was chosen in the page
// there, none for the page as it opens.
export type DesignNote = { state: DesignState; x: number; y: number; under: string; text: string; view?: string };
export type ScreenVersion = { screen: DesignScreen; version: number };

// Why a run waits in the design step or in Compare.
export const CHOOSE_PATH = 'Choose how to start: design first';
export const LOOK_AT_DESIGN = 'Look at the design';
export const LOOK_AT_BUILT = 'Look at the built screens';
export const DESIGN_DIR = '.mekk/designs';
export const MAX_DESIGN_BYTES = 1_000_000;
export const SCREENS_FILE = 'screens.json';
export const COMPARE_FILE = 'compare.json';
const VERSION_FILE = new RegExp(`^(${KEBAB})\\.v([1-9]\\d{0,3})\\.(?:html|sketch\\.json)$`);
export const designDir = (slug: string) => `${DESIGN_DIR}/${slug}`;
export const screensPath = (slug: string) => `${designDir(slug)}/${SCREENS_FILE}`;
export const comparePath = (slug: string) => `${designDir(slug)}/${COMPARE_FILE}`;
export const builtDir = (slug: string) => `${designDir(slug)}/built`;
// The page the apps show of a version. On disk a version is a sketch, or this file when it is from before sketches.
export const versionFile = (id: string, version: number) => `${id}.v${version}.html`;
export const versionSketch = (id: string, version: number) => `${id}.v${version}${SKETCH_FILE}`;
export const versionPath = (slug: string, id: string, version: number) =>
  `${designDir(slug)}/${versionSketch(id, version)}`;
export const pagePath = (slug: string, id: string, version: number) => `${designDir(slug)}/${versionFile(id, version)}`;
export const builtFile = (id: string, state: DesignState, theme: DesignTheme) => `${id}.${state}.${theme}.png`;
// A screen with a small change as it was before the build.
export const beforeFile = (id: string, theme: DesignTheme) => `${id}.before.${theme}.png`;

export function parseVersionFile(name: string) {
  const m = VERSION_FILE.exec(name);
  return m && { id: m[1], version: +m[2] };
}

// A folder or file name from a few words, `or` when none of them can be in one.
export const slugOf = (text: string, or: string) =>
  text
    .normalize('NFKD')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, ' ')
    .trim()
    .slice(0, 40)
    .trim()
    .replace(/ /g, '-') || or;

// Whether a text is about the phone app.
export const isPhone = (text: string) => /\b(phone|android|mobile)\b/i.test(text);

const decoded = (text: string) =>
  text
    .replace(/&quot;/g, '"')
    .replace(/&#39;|&apos;/g, "'")
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&amp;/g, '&');

function attribute(tag: string, name: string) {
  const m = new RegExp(`\\s${name}\\s*=\\s*(?:"([^"]*)"|'([^']*)')`, 'i').exec(tag);
  return m && decoded(m[1] ?? m[2]).trim();
}

// What a version says about itself. A state that is not in `states` cannot occur and gets no button.
export function designMeta(html: string): { summary: string; states: DesignState[] } {
  const sketch = readSketch(html);
  if (sketch) {
    const kinds = [...stateKinds(sketch).values()];
    return { summary: '', states: DESIGN_STATES.filter((s) => kinds.includes(s)) };
  }
  const tags = [...html.matchAll(/<meta\b(?:"[^"]*"|'[^']*'|[^>"'])*>/gi)].map((m) => m[0]);
  const content = (name: string) => {
    const tag = tags.find((t) => attribute(t, 'name')?.toLowerCase() === name);
    return (tag && attribute(tag, 'content')) || '';
  };
  const without = content('design-without')
    .toLowerCase()
    .split(/[\s,]+/);
  return {
    summary: content('design-summary'),
    states: DESIGN_STATES.filter((s) => s === 'filled' || !without.includes(s)),
  };
}

// Unsure answers, such as "small or layout", count as the larger change, so a screen never skips its design by accident.
function change(value: unknown, where: string): ScreenChange {
  const said = words(value, where).toLowerCase();
  if (said === 'small') return 'small';
  return /\bnew\b/.test(said) ? 'new' : 'layout';
}

export function readScreen(value: unknown, at: string): DesignScreen {
  const s = fields(value, at);
  const name = words(s.name, `${at}.name`);
  // A spec lists screens by name, with commas between them.
  if (/[,\r\n]/.test(name)) throw new Broken(`${at}.name has a comma or a line break`);
  const ref = s.reference === undefined || s.reference === null ? null : fields(s.reference, `${at}.reference`);
  return {
    id: kebab(s.id, `${at}.id`),
    name,
    app: oneOf(s.app, ['desktop', 'phone'], `${at}.app`),
    change: change(s.change, `${at}.change`),
    why: words(s.why, `${at}.why`),
    ...(ref && {
      reference: { name: words(ref.name, `${at}.reference.name`), image: words(ref.image, `${at}.reference.image`) },
    }),
  };
}

export const APP_VIEW: Record<DesignApp, string> = {
  desktop: 'the desktop app, 1280px wide',
  phone: 'the phone app, 390px wide',
};

export const noteLine = (n: DesignNote, i: number) =>
  `${i + 1}. In the ${n.state} state${n.view ? ` with ${n.view} chosen` : ''}, at ${Math.round(n.x)}% from the left and ${Math.round(n.y)}% from the top${n.under ? `, on ${JSON.stringify(n.under)}` : ''}: ${n.text}`;

// What you said about a version: the text of the box and the pinned notes.
export type DrawAsk = { text: string; notes: DesignNote[] };

export const screenRef = ({ screen: s, version }: ScreenVersion) => `${s.name} (design v${version})`;

// One line per approved screen a task changes, for the task's own file.
export const taskDesigns = (slug: string, screens: DesignScreen[], named: { name: string; version?: number }[]) =>
  named.flatMap(({ name, version }) => {
    const s = screens.find((x) => x.name.toLowerCase() === name.toLowerCase());
    return s && version ? [`- ${s.name}: ${versionPath(slug, s.id, version)}`] : [];
  });

// For the file of the first task that changes a screen without a design. dir: the design's folder, as a full path,
// because a helper works in a folder of its own.
export const beforePictures = (dir: string, screens: DesignScreen[]) => [
  `Before you change any code, take a picture of each screen below as it is now, filled with content, in light and in dark, in the way this project's AGENTS.md says pictures are taken. Skip a picture whose file exists. When one cannot be taken, go on without it.`,
  ...screens.map((s) => `- ${s.name}: ${DESIGN_THEMES.map((t) => `${dir}/${beforeFile(s.id, t)}`).join(' and ')}`),
];

export const DIFFERENCE_RULE =
  'Look at every picture beside the design in the same state and theme. A difference is something a user would see: a missing, extra or moved part, other wording, spacing, size or colour, or a state without its way out. Example content that differs is not a difference.';

export const oneLine = (text: string) => text.replace(/\s+/g, ' ').trim();

// A built screen that goes back, as a task for the spec with its lines under it. markdown: the spec, where the round
// makes the task's text its own, because a run knows a task by its text.
export function sentBackTask(
  markdown: string,
  o: {
    slug: string;
    screen: DesignScreen;
    version?: number;
    differences: CompareDifference[];
    note: string;
    // Set by a build that counts the rounds itself.
    round?: number;
  },
) {
  const { slug, screen: s, version, note } = o;
  const title = `${version ? `Make the built screen ${s.name} match its design` : `Change the built screen ${s.name}`}, round`;
  let round = o.round ?? 1;
  while (!o.round && markdown.includes(`${title} ${round}`)) round++;
  const ref = version ? screenRef({ screen: s, version }) : `${s.name}${s.change === 'small' ? ' (small)' : ''}`;
  return [
    `${title} ${round}`,
    ...o.differences.map(
      (d, i) =>
        `  Difference ${i + 1}, in the ${d.state} state, at ${Math.round(d.x)}% from the left and ${Math.round(d.y)}% from the top of the built picture: ${oneLine(d.text)}`,
    ),
    ...(note.trim() ? [`  Note from the user, which goes before the design: ${oneLine(note)}`] : []),
    `  Pictures of it as built: ${builtDir(slug)}`,
    `  Screens: ${ref}`,
    '  Done when: what stands above is right in every state and in both themes.',
  ].join('\n');
}
