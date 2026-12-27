import { KEBAB } from './fields.js';
import { oneLine, parseVersionFile, type DesignApp } from './design.js';

// The file of a feature, .mekk/builds/<build>/<feature>.md: what you agreed on, and what its planning adds to it: what was
// decided, the sketches of its screens and the tasks, which the build agent ticks.

export type FeatureTask = { name: string; done: boolean; group?: string };
// Tasks that one builder builds. after: the groups that have to finish first.
export type FeatureGroup = { name: string; after: string[] };
export type FeatureSketch = { screen: string; name: string; app: DesignApp; slug: string; version: number };

const HEADING = /^##\s+(.+?)\s*$/;
const GROUP = /^###\s+(.+?)\s*$/;
const AFTER = /^(?:[-*+]\s+)?After:\s*(.+?)\s*$/i;
const BOX = /^[-*+]\s+\[([ xX])\]\s+(.+)$/;
const FENCE = /^\s*(`{3}|~{3})/;
const SKETCH = new RegExp(
  `^[-*+]\\s+(.+?)\\s+\\((desktop|phone)\\):\\s+\`?\\S*?\\.(?:mekk|agentview)/designs/(${KEBAB})/([^/\\s\`]+)\`?\\s*$`,
);

// The lines under one heading, by their place in the file.
function under(text: string, title: string) {
  let inside = false;
  let code = false;
  return text.split('\n').flatMap((line, at) => {
    if (FENCE.test(line)) code = !code;
    const heading = code ? null : HEADING.exec(line);
    if (heading) inside = heading[1].toLowerCase() === title;
    return inside && !heading && !code ? [{ line, at }] : [];
  });
}

// With a group only its own.
function boxes(text: string, only?: string) {
  let group: string | undefined;
  const all = under(text, 'tasks').flatMap(({ line, at }) => {
    group = GROUP.exec(line)?.[1] ?? group;
    const m = BOX.exec(line);
    return m ? [{ at, done: m[1] !== ' ', text: m[2], group }] : [];
  });
  return only === undefined ? all : all.filter((b) => b.group === only);
}

// The first sentence is the name of a task. A dot inside a file name does not end it.
const nameOf = (text: string) => oneLine(text.replaceAll('**', '')).replace(/[.:!?](?:\s.*)?$|[.:!?]\s.*$/, '');

export const featureTasks = (text: string, group?: string): FeatureTask[] =>
  boxes(text, group).map((b) => ({ name: nameOf(b.text), done: b.done, ...(b.group && { group: b.group }) }));

const readGroups = (text: string) => {
  const groups: FeatureGroup[] = [];
  for (const { line } of under(text, 'tasks')) {
    const name = GROUP.exec(line)?.[1];
    const after = AFTER.exec(line)?.[1];
    if (name) groups.push({ name, after: [] });
    else if (after) groups.at(-1)?.after.push(...after.split(',').map((x) => x.trim()));
  }
  return groups;
};

// The groups its tasks stand in, in their order, or what is wrong with them. None when one builder builds it all.
export function featureGroups(text: string): { groups: FeatureGroup[] } | { problem: string } {
  const groups = readGroups(text);
  const tasks = featureTasks(text);
  const loose = groups.length ? tasks.find((t) => !t.group) : undefined;
  if (loose) return { problem: `the task "${loose.name}" stands in no group` };
  for (const [i, { name, after }] of groups.entries()) {
    if (name.includes(',')) return { problem: `the group "${name}" has a comma: leave it out` };
    if (groups.findIndex((g) => g.name === name) !== i) return { problem: `two groups are called "${name}"` };
    if (!tasks.some((t) => t.group === name)) return { problem: `the group "${name}" has no task` };
    const wrong = after.find((a) => !groups.slice(0, i).some((g) => g.name === a));
    if (wrong !== undefined)
      return {
        problem: `"${name}" comes after "${wrong}", and no group above it has that name. Put it above, and let no two groups wait for each other`,
      };
  }
  return { groups: groups.length > 1 ? groups : [] };
}

// What its design decided, each with its reason. A line that goes on under it belongs to it.
export function decidedIn(text: string) {
  const lines = under(text, 'decided').map((x) => x.line);
  const items = lines.join('\n').split(/^[-*+]\s+/m);
  return items.map(oneLine).filter(Boolean);
}

// Ticks the first task that is open, of this group when there is one.
export function tickNext(text: string, group?: string) {
  const next = boxes(text, group).find((b) => !b.done);
  const lines = text.split('\n');
  if (next) lines[next.at] = lines[next.at].replace(/\[ \]/, '[x]');
  return lines.join('\n');
}

// For a feature whose planning wrote no tasks: it is one.
export const withOneTask = (text: string, name: string) =>
  boxes(text).length ? text : `${text.trimEnd()}\n\n## Tasks\n- [ ] ${oneLine(name)}\n`;

// The sketches it names, or the line that cannot be read.
export function featureSketches(text: string): { sketches: FeatureSketch[] } | { problem: string } {
  const sketches: FeatureSketch[] = [];
  for (const { line } of under(text, 'sketches')) {
    if (!/^[-*+]\s/.test(line)) continue;
    const m = SKETCH.exec(line);
    const file = m && parseVersionFile(m[4]);
    if (!m || !file) return { problem: line.trim() };
    sketches.push({ screen: file.id, name: m[1], app: m[2] as DesignApp, slug: m[3], version: file.version });
  }
  return { sketches };
}
