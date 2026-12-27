import { STEP_FROM } from '../../../../../shared/build/build.js';
import { fixText } from '../fixes.js';
import { type ComparedScreen, oneLine, screenRef } from '../../../../../shared/build/design.js';
import type { StepKind } from '../../../../../shared/protocol.js';
import { plural } from '../../../../../shared/util.js';
import { askedNow, closing, endTry, newTask, note, stopAgent, titleOf, type Draft } from './draft.js';
import { featureOfScreen, LATER, laterOf, madeBy, stepsOf, waitsForPlan, type Next } from './features.js';
import type { Adding, Build, EngineFeature, EngineScreen, EngineTask, Needs, NewTask, StepOut } from './types.js';

// What comes after the tasks. Each feature gets a check and one review of its code and its screens by an agent that built
// none of it, and the build ends with a recap. What a review or a check finds becomes tasks of its feature, until nothing is
// wrong anymore.

// What the user has now, once everything is over.
export function recapStep(b: Build): Next | null {
  const seen = b.tasks.filter((t) => t.step === 'done' && t.tries.length).map((t) => t.n);
  const last = b.steps?.filter((s) => s.kind === 'recap').at(-1)?.seen;
  return b.final && seen.some((n) => !last?.includes(n)) ? { kind: 'recap', seen } : null;
}

export function openStep(d: Draft, { kind, ...next }: Next) {
  d.b.steps ??= [];
  const n = STEP_FROM + d.b.steps.length + 1;
  const t: EngineTask = { ...newTask(n, { text: titleOf({ n, kind }), files: [] }), kind, ...next };
  d.b.steps.push(t);
  if (kind === 'check') {
    t.step = 'ready';
    d.b.queue.push(n);
  }
  return t;
}

function add(
  d: Draft,
  item: Omit<Extract<Adding, { text: string }>, 'id'> | Omit<Extract<Adding, { screen: string }>, 'id'>,
) {
  d.b.adding ??= [];
  d.b.adding.push({ ...item, id: ++d.b.says });
}

// Whether a step may send its feature back by itself: as long as the work since the last such step changed something, and
// not past the stop time or the weekly cap. Otherwise what is still wrong is in the result.
function maySendBack(d: Draft, t: EngineTask) {
  const last = stepsOf(d.b, t.feature, t.kind as StepKind)
    .filter((s) => s !== t && !s.out?.problem)
    .at(-1);
  const since = d.b.tasks.filter((x) => t.seen?.includes(x.n) && !last?.seen?.includes(x.n));
  return !closing(d) && (!last || since.some((x) => x.commits.length));
}

// Takes in what a step gave, and asks for the tasks that follow from it. detail: what the check command said.
export function endStep(d: Draft, t: EngineTask, out: StepOut, screens: ComparedScreen[] = [], detail = '') {
  Object.assign(t, { step: 'done', out });
  t.needs = t.resume = t.waitUntil = undefined;
  t.owed = [];
  endTry(d, t, 'done');
  stopAgent(d, t);
  note(d, out.problem ? `${titleOf(t)} gave no result` : `${titleOf(t)} is done`, out.problem ?? gave(t, screens), t.n);
  if (t.kind === 'recap') return;
  if (t.kind === 'plan') return planned(d, t, out);
  // An idea stays on the Board until you have looked at it.
  if (t.kind === 'look') return;
  if (maySendBack(d, t)) fixes(d, t, out, detail);
  if (t.due) compared(d, t, out, screens);
}

function gave({ kind, out }: EngineTask, screens: ComparedScreen[]) {
  if (kind === 'check') return out?.result === 'none' ? 'The command did not run' : `The command ${out?.result}`;
  if (kind === 'plan')
    return out?.screens?.length ? plural(out.screens.length, 'sketch', 'sketches') : 'Its tasks are written';
  if (kind === 'look') return out?.idea ? `It worked out ${out.idea}` : 'It found nothing more';
  if (kind !== 'review') return '';
  const found = `${plural(out?.findings?.length ?? 0, 'bug')}, and it fixed ${plural(out?.fixed?.length ?? 0, 'small thing')} itself`;
  return screens.length ? `${found}. It looked at ${plural(screens.length, 'screen')}` : found;
}

// A feature that is planned is one task, or one for each group, whose agent does what the feature's own file lists.
function planned(d: Draft, t: EngineTask, { screens = [], groups = [] }: StepOut) {
  const f = d.b.features.find((x) => x.id === t.feature);
  if (!f || !waitsForPlan(f)) return;
  f.unplanned = undefined;
  for (const s of screens) {
    const old = d.b.screens?.find((x) => x.id === s.id);
    if (old) lookAgain(Object.assign(old, s));
    else d.b.screens = [...(d.b.screens ?? []), { ...s, tasks: [] }];
  }
  f.screens = [...new Set([...(f.screens ?? []), ...screens.map((s) => s.id)])];
  const own = (d.b.screens ?? []).filter((s) => f.screens?.includes(s.id)).map((s) => screenLine(d.b, s.name));
  const under = [...(own.length ? [`Screens: ${own.join(', ')}`] : []), ...(f.text ? [`What: ${f.text}`] : [])];
  const one = {
    files: [],
    feature: f.id,
    planned: true as const,
    under,
    ...(f.afterStop && { afterStop: true as const }),
  };
  if (!groups.length) return add(d, { text: f.name, ...one });
  for (const group of groups) add(d, { text: `${f.name}: ${group.name}`, group, ...one });
}

// As the spec names a screen, with the approved version when it is drawn.
function screenLine(b: Build, name: string) {
  const s = b.screens?.find((x) => x.name === name);
  if (!s) return name;
  return s.version ? screenRef({ screen: s, version: s.version }) : `${s.name} (${s.change})`;
}

// The first task of the chat that built `n`, which its later fixes went on in too. Without one that is known, the last
// one that was built.
function chatOf(d: Draft, t: EngineTask, n?: number) {
  const made = d.b.tasks.filter((x) => t.seen?.includes(x.n) && x.tries.length);
  const by = made.find((x) => x.n === n) ?? made.at(-1);
  return by && { chat: by.chat ?? by.n };
}

function fixes(d: Draft, t: EngineTask, out: StepOut, detail: string) {
  if (out.result === 'failed') {
    const text = fixText(`\`${d.b.check.command}\` fails`);
    add(d, { text, files: [], feature: t.feature, ...chatOf(d, t), ...(detail && { detail }) });
  }
  // One fix for each agent that built something wrong, with all that is wrong there.
  const left = (out.findings ?? []).map((f) => ({ f, ...chatOf(d, t, builtBy(d, t, f)) }));
  for (const chat of new Set(left.map((x) => x.chat))) {
    const [first, ...more] = left.filter((x) => x.chat === chat).map((x) => x.f);
    const text = fixText(first.text);
    for (const f of [first, ...more]) f.task = text;
    const under = more.map((f) => `Also fix: ${oneLine(f.text)}`);
    add(d, { text, files: [], feature: t.feature, chat, ...(under.length && { under }) });
  }
}

// The task whose agent built the group the review named.
function builtBy(d: Draft, t: EngineTask, f: NonNullable<StepOut['findings']>[number]) {
  const own = d.b.features.find((x) => x.id === t.feature)?.tasks ?? [];
  return f.built ?? d.b.tasks.find((x) => f.group && x.group === f.group && own.includes(x.n))?.n;
}

// You want a problem fixed that the review left.
export function fixAgain(d: Draft, t: EngineTask, f: NonNullable<StepOut['findings']>[number]) {
  f.task = fixText(f.text);
  add(d, { text: f.task, files: [], feature: t.feature, ...chatOf(d, t, builtBy(d, t, f)), ...askedNow(d) });
}

function lookedAt(d: Draft, t: EngineTask, s: EngineScreen, got: ComparedScreen) {
  s.compared = { differences: got.differences, ...(got.problem && { problem: got.problem }) };
  if (got.pictures.length) s.shot = { at: d.at, task: t.n, pictures: got.pictures };
}

function compared(d: Draft, t: EngineTask, { problem }: StepOut, found: ComparedScreen[]) {
  for (const s of d.b.screens ?? []) {
    // You may have answered it meanwhile.
    if (!t.due?.includes(s.id) || s.back) continue;
    lookedAt(d, t, s, found.find((f) => f.id === s.id) ?? { id: s.id, pictures: [], differences: [], problem });
  }
}

// It is not the screen anymore that the review or you looked at.
export function lookAgain(s: EngineScreen) {
  s.compared = s.accepted = undefined;
}

export function goBack(d: Draft, s: EngineScreen, text: string, feature = featureOfScreen(d.b, s)?.id ?? LATER) {
  const files = d.b.tasks.filter((t) => s.tasks.includes(t.n)).flatMap((t) => t.files);
  s.round = (s.round ?? 0) + 1;
  const chat = madeBy(d.b, s, feature) ?? madeBy(d.b, s);
  add(d, {
    feature,
    screen: s.id,
    note: text,
    round: s.round,
    differences: s.compared?.differences ?? [],
    files: [...new Set(files)],
    ...(chat && { chat }),
    ...askedNow(d),
  });
  s.back = { note: text, differences: s.compared?.differences ?? [] };
  lookAgain(s);
}

// A step waits for you only with a check that you have to clear or a question of a planning. Any other goes on without a
// result, and the build says so.
export function block(d: Draft, t: EngineTask, needs: Needs) {
  const waits = t.kind === 'check' || (t.kind === 'plan' && needs.answers?.length);
  if (t.kind && (!waits || d.b.auto))
    return endStep(d, t, { problem: needs.text, ...(t.kind === 'check' && { result: 'none' }) });
  t.step = 'blocked';
  t.needs = needs;
  t.resume = t.waitUntil = undefined;
  note(d, `${titleOf(t)} needs you`, needs.text, t.n);
  if (!d.b.auto) d.commands.push({ kind: 'needs_you', task: t.n, needs });
}

// Adds a task at the end of the list, to its feature and to the screens it changes.
export function pushTask(d: Draft, task: NewTask, feature: EngineFeature = laterOf(d.b)) {
  const t = newTask(d.b.tasks.length + 1, task);
  d.b.tasks.push(t);
  feature.tasks.push(t.n);
  const names = task.screens?.map((s) => s.toLowerCase()) ?? [];
  for (const s of d.b.screens ?? []) if (names.includes(s.name.toLowerCase())) s.tasks.push(t.n);
  return t;
}

// The task is merged, so its screen is no longer what you or the review looked at.
export function screensChanged(d: Draft, t: EngineTask) {
  for (const s of d.b.screens ?? []) {
    if (!s.tasks.includes(t.n)) continue;
    lookAgain(s);
    // The picture you sent back never stands for the new screen. Without a drawing, a new picture is all it needs.
    if (s.back?.task === t.n || !s.version) s.shot = undefined;
  }
  for (const s of d.b.screens ?? []) if (s.back?.task === t.n) s.back = undefined;
}
