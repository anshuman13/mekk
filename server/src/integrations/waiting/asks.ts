import { askPreview, OPEN_FOR_ALL } from '../../../../shared/chat/askPreview.js';
import type {
  BuildAct,
  BuildQuestion,
  ClientMessage,
  PendingPermission,
  PendingQuestion,
  PendingRequest,
} from '../../../../shared/protocol.js';
import { wasCut } from './cutInput.js';

// A button of a notification. reply: it takes words. open: it opens the chat in Mekk.
export type Button = { id: string; label: string; reply?: true; open?: true };

// What a notification says and offers. picks: the whole answers behind the buttons pick:0, pick:1 and so on.
// build: the question of a build it answers.
export type Ask = {
  text: string;
  detail?: string;
  buttons: Button[];
  picks?: string[];
  build?: { run: string; task?: number; line?: string };
};

// What the closed banner shows under its two titles. macOS cuts what is longer.
const BANNER = { rows: 2, width: 40 };
const MIN_PICKS = 2;
const MAX_PICKS = 3;
const MAX_LABEL = 40;

const OPEN: Button = { id: 'open', label: 'Open', open: true };
const DENY: Button = { id: 'deny', label: 'Deny' };
const ALLOW: Button = { id: 'allow', label: 'Allow' };
const REPLY: Button = { id: 'reply', label: 'Reply', reply: true };

export const PLAN_READY = 'The plan is ready to read';
export const readPlan = (): Ask => ({ text: PLAN_READY, buttons: [OPEN] });
// What it asks for: to answer, to read a plan, or anything else.
export const askKind = ({ text, buttons }: Ask) => {
  if (text === PLAN_READY) return 'plan';
  return buttons.some((b) => b.id === 'reply') ? 'question' : 'request';
};
export const onlyOpen = (text: string): Ask => ({ text, buttons: [OPEN] });

const numbered = (all: string[]) => all.map((a, i) => `${i + 1}. ${a}`);
const onButtons = (labels: string[]) => labels.length >= MIN_PICKS && labels.length <= MAX_PICKS;
const picking = (labels: string[]): Button[] =>
  onButtons(labels) ? labels.map((l, i) => ({ id: `pick:${i}`, label: l.slice(0, MAX_LABEL) })) : [];

// The one question of a request, which a notification can answer.
const only = (r: PendingRequest | undefined) =>
  r?.kind === 'question' && r.questions.length === 1 ? r.questions[0] : undefined;

function askOfQuestion(r: PendingQuestion): Ask {
  const q = only(r);
  if (!q) return onlyOpen(r.questions[0]?.question ?? 'It has a question');
  const labels = q.options.map((o) => o.label);
  const buttons = q.multiSelect ? [] : picking(labels);
  return {
    text: q.question,
    ...(!buttons.length && labels.length && { detail: numbered(labels).join('\n') }),
    buttons: [...buttons, REPLY],
    ...(buttons.length && { picks: labels }),
  };
}

function askOfPermission(r: PendingPermission): Ask {
  if (r.toolName === 'ExitPlanMode') return readPlan();
  const { title, detail, complete } = askPreview(r, BANNER);
  const whole = complete && !wasCut(r.input);
  const said = title ? (whole ? [title, detail].filter(Boolean).join('\n') : `${title}. ${OPEN_FOR_ALL}`) : detail;
  const allow = whole && !r.confirmFirst && !r.cantUndo;
  return { text: r.title, ...(said && { detail: said }), buttons: [DENY, allow ? ALLOW : OPEN] };
}

export const askOfRequest = (r: PendingRequest): Ask => (r.kind === 'question' ? askOfQuestion(r) : askOfPermission(r));

export function askOfBuild(run: string, q: Exclude<BuildQuestion, { kind: 'request' }>): Ask {
  const { text, example, answers = [] } = q.needs;
  const picks = answers.map((a) => a.text);
  const told = answers.map((a) => [a.text, a.result].filter(Boolean).join(', '));
  const labels = told.every((t) => t.length <= MAX_LABEL) ? told : picks;
  const buttons = picking(labels);
  const detail = [example, ...(buttons.length && labels === told ? [] : numbered(told))].filter(Boolean).join('\n');
  const check = q.kind === 'check';
  return {
    text,
    ...(detail && { detail }),
    buttons: buttons.length || !check ? [...buttons, ...(check ? [] : [REPLY])] : [OPEN],
    ...(buttons.length && { picks }),
    build: { run, ...(check ? { line: q.line } : { task: q.task }) },
  };
}

// Your own words. The number or the label of an answer stands for that answer.
function wordsFor(labels: string[], typed: string) {
  const said = typed.trim();
  return labels[Number(said) - 1] ?? labels.find((l) => l.toLowerCase() === said.toLowerCase()) ?? said;
}

// What a button sends for a request that is still open; undefined when only its chat can answer it.
export function commandFor(r: PendingRequest, button: string, said: string): ClientMessage | undefined {
  if (r.kind === 'permission') {
    if (button === 'deny') return { type: 'permission', id: r.id, allow: false };
    return button === 'allow' && !r.confirmFirst && !r.cantUndo
      ? { type: 'permission', id: r.id, allow: true }
      : undefined;
  }
  const q = only(r);
  if (!q || !said.trim()) return undefined;
  const labels = q.multiSelect ? [] : q.options.map((o) => o.label);
  const answer = button === 'reply' ? wordsFor(labels, said) : labels.find((l) => l === said);
  return answer === undefined ? undefined : { type: 'answer', id: r.id, answers: { [q.question]: answer } };
}

const sameQuestion = (q: BuildQuestion, { task, line }: NonNullable<Ask['build']>) =>
  q.kind === 'check' ? task === undefined && q.line === line : q.kind !== 'request' && q.task === task;

// The same for a question of a build, of which `open` are the ones it asks now. `text` is what the notification asked:
// a task can ask again. The first answer about the check command runs it.
export function actFor(open: BuildQuestion[], ask: Ask, button: string, said: string): BuildAct | undefined {
  const { build, text } = ask;
  const q = build && open.find((x) => sameQuestion(x, build) && x.needs.text === text);
  if (!q || !said.trim()) return undefined;
  const answers = q.needs.answers?.map((a) => a.text) ?? [];
  if (q.kind === 'check' && !answers.includes(said)) return undefined;
  if (q.kind === 'check') return { op: 'check', line: q.line, run: said === answers[0] };
  if (q.kind === 'request') return undefined;
  return { op: 'answer', task: q.task, text: button === 'reply' ? wordsFor(answers, said) : said };
}
