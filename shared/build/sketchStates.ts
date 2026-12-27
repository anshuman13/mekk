import type { DesignState } from './design.js';

// The states of a sketch (server/src/guides/sketch.md), which have names of their own, and which of the four states of a
// design each one is.

export type SketchFile = { app: 'desktop' | 'phone'; states?: { name: string; page?: unknown }[] };

export const stateSlug = (name: string) => name.toLowerCase().replace(/[^\p{L}\p{N}]/gu, '-');

const KINDS = ['failed', 'loading', 'empty'] as const;

// The text of a sketch as JSON, null for an HTML page.
export function readSketch(text: string): SketchFile | null {
  if (!text.trimStart().startsWith('{')) return null;
  try {
    return JSON.parse(text) as SketchFile;
  } catch {
    return null;
  }
}

// The parts a sketch asks for that the design system does not have, by name.
export function newParts(text: string) {
  const names = new Set<string>();
  const walk = (value: unknown) => {
    if (typeof value !== 'object' || value === null) return;
    const { new: part } = value as { new?: { name?: unknown } };
    if (typeof part?.name === 'string') names.add(part.name);
    for (const v of Object.values(value)) walk(v);
  };
  walk(readSketch(text));
  return [...names];
}

// By its slug: a state with the name of a kind is that one, and else the part it shows tells. The first of a kind counts.
export function stateKinds({ states = [] }: SketchFile) {
  const kinds = new Map<string, DesignState>([['filled', 'filled']]);
  const take = (slug: string, kind: DesignState | undefined) => {
    if (kind && !kinds.has(slug) && ![...kinds.values()].includes(kind)) kinds.set(slug, kind);
  };
  for (const { name } of states)
    take(
      stateSlug(name),
      KINDS.find((k) => k === stateSlug(name)),
    );
  for (const { name, page } of states) {
    const parts = JSON.stringify(page ?? []);
    take(
      stateSlug(name),
      KINDS.find((k) => parts.includes(`"${k}":`)),
    );
  }
  return kinds;
}

// Each state once, in the order of the sketch. kind: the one of the four it is, none for a state the four do not have.
export type SketchState = { name: string; slug: string; kind?: DesignState };

export function statesOf(sketch: SketchFile): SketchState[] {
  const kinds = stateKinds(sketch);
  const names = ['Filled', ...(sketch.states ?? []).map((s) => s.name)];
  const all = names.map((name) => ({ name, slug: stateSlug(name) }));
  return all
    .filter((s, i) => all.findIndex((o) => o.slug === s.slug) === i)
    .map((s) => ({ ...s, ...(kinds.has(s.slug) && { kind: kinds.get(s.slug) }) }));
}

// By its name in the sketch, or else by the one of the four it is.
export const stateNamed = (states: SketchState[], said: string) =>
  states.find((s) => s.slug === stateSlug(said.trim())) ?? states.find((s) => s.kind === said.trim().toLowerCase());
