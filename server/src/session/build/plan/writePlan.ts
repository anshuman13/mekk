import path from 'node:path';
import { parsePlan, planScreens, type Plan, type PlanScreen } from '../../../../../shared/build/plan/plan.js';
import { planSpec } from '../../../../../shared/build/plan/spec.js';
import { designMeta, versionPath } from '../../../../../shared/build/design.js';
import { newParts, readSketch } from '../../../../../shared/build/sketchStates.js';
import type { Fields } from '../../../../../shared/build/fields.js';
import { plural } from '../../../../../shared/util.js';
import {
  copyNow,
  copyReference,
  keepVersion,
  passed,
  problemOf,
  readState,
  readVersion,
  versionFiles,
  writeIn,
  writeState,
  type SavedDesign,
  type SavedVersion,
} from '../design/designFiles.js';
import { CHECK } from '../../../guides/guides.js';
import { promptOnDisk } from '../../../workspace/mekk.js';
import {
  featureFiles,
  hashOf,
  readPlan,
  readSpec,
  specHash,
  specPathOf,
  writePlanFile,
  type SavedPlan,
} from './planFiles.js';

// Takes in the plan with its drawings and writes the spec from it. Everything is checked before the plan, the spec or the
// state is written, so a refused plan leaves the last one as it was.

// The `run` of a design that belongs to a plan.
const RUN = 'plan';

type Drawing = { screen: PlanScreen; version: number; data: Buffer; saved: SavedVersion };

const refuse = (why: string): never => {
  throw new Error(`Plan not written: ${why}`);
};

function readDrawings(cwd: string, plan: Plan, before: SavedDesign | null) {
  const files = versionFiles(cwd, plan.slug);
  return planScreens(plan).flatMap((screen): Drawing[] => {
    const version = Math.max(0, ...files.filter((f) => f.id === screen.id).map((f) => f.version));
    const file = promptOnDisk(cwd, versionPath(plan.slug, screen.id, version || 1));
    if (!version) {
      if (screen.change === 'small') return [];
      return refuse(`the screen "${screen.id}" has no sketch. Make it in ${file} first.`);
    }
    const got = readVersion(cwd, plan.slug, screen.id, version);
    if ('problem' in got) return refuse(`${file}: ${problemOf(got.problem)}.`);
    const text = got.data.toString('utf8');
    if (!readSketch(text) && !/<html[\s>]/i.test(text)) return refuse(`${file} is not a sketch.`);
    if (!passed(cwd, plan.slug, screen.id, version, got.data))
      return refuse(`${file} is not checked. Run \`${CHECK} ${file}\` first.`);
    const old = before?.versions.find((v) => v.screen === screen.id && v.version === version);
    const at = old ? Math.max(old.at, got.at) : got.at;
    return [{ screen, version, data: got.data, saved: { screen: screen.id, version, at, ...designMeta(text) } }];
  });
}

function checkPlace(cwd: string, slug: string, chat: string, old: SavedPlan | null) {
  if (old?.started)
    refuse(
      `the build of "${slug}" has started. To change what a task that has not started is told, edit ${specPathOf(cwd, slug)}, or the file of a feature beside it: each task and feature reads it when it starts. Leave the order of the tasks and what is done as they are.`,
    );
  if (old && old.chat !== chat) refuse(`"${slug}" is the plan of another chat. Use another slug.`);
  const state = readState(cwd, slug);
  if (!old && state && state.run !== RUN) refuse(`"${slug}" is the design of another build. Use another slug.`);
  if (readSpec(cwd, slug) === null) return;
  if (!old && !state) refuse(`${specPathOf(cwd, slug)} exists and has no plan. Use another slug.`);
}

// The picture may be gone by a later change of the plan, and then its copy stays.
function copyPictures(cwd: string, plan: Plan, old: SavedPlan | null, before: SavedDesign | null) {
  const now: Record<string, string> = {};
  const pictures: Record<string, string> = {};
  for (const { id, now: today, reference } of planScreens(plan)) {
    const last = old && planScreens(old.plan).find((s) => s.id === id);
    const wrong = (what: string, file: string) =>
      refuse(`the ${what} of "${id}", ${file}, is not a PNG, JPEG or WebP picture inside this project.`);
    const nowBefore = last?.now === today ? old?.now[id] : undefined;
    if (today) now[id] = copyNow(cwd, plan.slug, id, today) ?? nowBefore ?? wrong('"now" picture', today);
    const image = last?.reference?.image === reference?.image ? before?.pictures[id] : undefined;
    if (reference)
      pictures[id] = copyReference(cwd, plan.slug, id, reference.image) ?? image ?? wrong('reference', reference.image);
  }
  return { now, pictures };
}

// The same state.json as the design step has, so its files, notes and Compare work for a plan too.
function designState(plan: Plan, before: SavedDesign | null, drawings: Drawing[], pictures: Record<string, string>) {
  const has = (v: { screen: string; version: number }) =>
    drawings.some((d) => d.screen.id === v.screen && d.version >= v.version);
  const older = (before?.versions ?? []).filter(
    (v) => has(v) && !drawings.some((d) => d.screen.id === v.screen && d.version === v.version),
  );
  return {
    run: RUN,
    list: { title: plan.title, screens: planScreens(plan).map(({ now: _, ...screen }) => screen) },
    listed: true,
    reason: '',
    draw: drawings.map((d) => d.screen.id),
    versions: [...older, ...drawings.map((d) => d.saved)].sort((a, b) => a.version - b.version),
    before: {},
    approved: {},
    unseen: [],
    notes: (before?.notes ?? []).filter(has),
    rounds: 0,
    pictures,
  } satisfies SavedDesign;
}

// The screens whose sketch has a part the design system does not have, which only you approve.
export const unknownParts = (cwd: string, plan: Plan) =>
  readDrawings(cwd, plan, readState(cwd, plan.slug)).flatMap(({ screen, data }) => {
    const parts = newParts(data.toString('utf8'));
    return parts.length ? [{ name: screen.name, parts }] : [];
  });

// What the agent has to look at once more, because no rule can tell whether it is right.
function reply(plan: Plan, unknown: ReturnType<typeof unknownParts>) {
  return [
    `Planned: ${plural(plan.parts.length, 'feature')}. To change one, change its task on the Board and plan again.`,
    ...unknown.map(
      (s) =>
        `The sketch of ${s.name} has a part the design system does not have: ${s.parts.join(', ')}. Unless the user has said yes to it, tell them what it is and ask.`,
    ),
    'When your turn ends, the chat shows a line that opens the plan. End it with one sentence on what it builds.',
  ].join(' ');
}

export function writePlan(o: {
  cwd: string;
  chat: string;
  input: Fields;
  at?: number;
  how?: SavedPlan['how'];
  // Its parts are for the build that goes on.
  joins?: boolean;
}) {
  const { cwd, chat } = o;
  const { input } = o;
  const slug = typeof input.slug === 'string' ? input.slug : '';
  const old = readPlan(cwd, slug);
  const how = o.how ?? old?.how;
  if (slug) checkPlace(cwd, slug, chat, old);
  const parsed = parsePlan(JSON.stringify(input));
  if ('problem' in parsed) return refuse(`${parsed.problem}.`);
  const { plan } = parsed;
  const before = readState(cwd, slug);
  const drawings = readDrawings(cwd, plan, before);
  const spec = planSpec(plan, Object.fromEntries(drawings.map((d) => [d.screen.id, d.version])));
  if ('problem' in spec) return refuse(`${spec.problem}.`);

  const { now, pictures } = copyPictures(cwd, plan, old, before);
  for (const d of drawings) keepVersion(cwd, slug, d.screen.id, d.version, d.data);
  writeState(cwd, slug, designState(plan, before, drawings, pictures));
  const file = specPathOf(cwd, slug);
  const own = featureFiles(plan);
  for (const f of [{ path: file, text: spec.text }, ...own])
    writeIn(cwd, path.dirname(f.path), path.basename(f.path), f.text);
  const saved: SavedPlan = {
    chat,
    at: Math.max(o.at ?? Date.now(), (old?.at ?? 0) + 1),
    plan,
    spec: specHash(
      spec.text,
      own.map((f) => f.text),
    ),
    drawn: Object.fromEntries(drawings.map((d) => [d.screen.id, { version: d.version, hash: hashOf(d.data) }])),
    now,
    ...(how && { how }),
    ...(o.joins && { joins: true }),
    ...(old?.settled && { settled: old.settled }),
  };
  writePlanFile(cwd, saved);
  const unknown = unknownParts(cwd, plan);
  return {
    saved,
    reply: reply(plan, unknown),
    asks: unknown.length > 0,
  };
}
