import { KEBAB } from './fields.js';
import { oneLine, parseVersionFile, type DesignApp } from './design.js';

// The file of a feature, .mekk/builds/<build>/<feature>.md: what you agreed on, and what its planning adds to it: what was
// decided, the sketches of its screens and the tasks, which the build agent ticks.

export type FeatureTask = { name: string; done: boolean };
export type FeatureSketch = { screen: string; name: string; app: DesignApp; slug: string; version: number };

const HEADING = /^##\s+(.+?)\s*$/;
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

const boxes = (text: string) =>
  under(text, 'tasks').flatMap(({ line, at }) => {
    const m = BOX.exec(line);
    return m ? [{ at, done: m[1] !== ' ', text: m[2] }] : [];
  });

// The first sentence is the name of a task. A dot inside a file name does not end it.
const nameOf = (text: string) => oneLine(text.replaceAll('**', '')).replace(/[.:!?](?:\s.*)?$|[.:!?]\s.*$/, '');

export const featureTasks = (text: string): FeatureTask[] =>
  boxes(text).map((b) => ({ name: nameOf(b.text), done: b.done }));

// What its design decided, each with its reason. A line that goes on under it belongs to it.
export function decidedIn(text: string) {
  const lines = under(text, 'decided').map((x) => x.line);
  const items = lines.join('\n').split(/^[-*+]\s+/m);
  return items.map(oneLine).filter(Boolean);
}

// Ticks the first task that is open.
export function tickNext(text: string) {
  const next = boxes(text).find((b) => !b.done);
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
