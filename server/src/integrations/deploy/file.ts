// The deploy file of an app: its places, and which of them customers use. A file with a mistake is refused as a whole, so
// a place never loses its protection without a word.
export type AppFile = { project: string; envs: { name: string; defaultBranchOnly: boolean }[] };

export class BadFile extends Error {
  file = '';
  constructor(
    readonly line: number,
    readonly why: string,
    readonly text: string,
  ) {
    super(`Nothing can go out. Line ${line} of the deploy file ${why}.`);
  }
}

const parses = (text: string) => {
  try {
    Bun.YAML.parse(text);
    return true;
  } catch {
    return false;
  }
};

// The reader does not say where it stopped: that is the line after the longest part that reads.
function badLine(lines: string[]) {
  let good = lines.length;
  while (good > 0 && !parses(lines.slice(0, good).join('\n'))) good--;
  return Math.min(good + 1, lines.length);
}

const isMap = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v);
const nameOf = (v: unknown) => (typeof v === 'string' || typeof v === 'number' ? String(v).trim() : '');

export function parseApp(text: string): AppFile {
  const lines = text.split('\n');
  // The line of the nth place with this key, or of the key itself.
  const lineOf = (key: string, nth = 0) => {
    const has = new RegExp(`(?:^|[\\s{,"'-])${key}["']?\\s*:`);
    const at = lines.flatMap((l, i) => (has.test(l.replace(/(^|\s)#.*/, '')) ? [i + 1] : []));
    return at[nth] ?? at.at(-1) ?? 1;
  };
  if (!parses(text)) throw new BadFile(badLine(lines), 'cannot be read', text);
  const doc = Bun.YAML.parse(text);
  if (!isMap(doc)) throw new BadFile(1, 'does not name the app', text);
  const project = nameOf(doc.project);
  if (!project) throw new BadFile(lineOf('project'), 'does not name the app', text);
  if (!Array.isArray(doc.environments)) throw new BadFile(lineOf('environments'), 'does not list the places', text);
  let marks = 0;
  const envs = doc.environments.map((e, i) => {
    const name = isMap(e) ? nameOf(e.name) : '';
    if (!isMap(e) || !name) throw new BadFile(lineOf('name', i), 'has a place without a name', text);
    const mark = e.default_branch_only;
    if ('default_branch_only' in e) marks++;
    if (![undefined, true, false, 'true', 'false'].includes(mark as boolean))
      throw new BadFile(lineOf('default_branch_only', marks - 1), 'says neither true nor false', text);
    return { name, defaultBranchOnly: String(mark) === 'true' };
  });
  return { project, envs };
}

export const labelOf = (name: string, project: string) => name.replace(`${project}/`, '');

const NAMED = /^(?:(?:prod|production)(?:[-_ ].*)?|live)$/i;

// The places customers use. The file's own mark says it; of several marked ones those named production, and without any
// mark the name alone.
export function guarded({ project, envs }: AppFile) {
  const marked = envs.filter((e) => e.defaultBranchOnly);
  const from = marked.length ? marked : envs;
  const named = from.filter((e) => NAMED.test(labelOf(e.name, project).split(':')[0]));
  return new Set((named.length ? named : marked).map((e) => e.name));
}
