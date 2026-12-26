import { MAX_NAME } from '../../../../../shared/build/plan/plan.js';
import { oneLine } from '../../../../../shared/build/design.js';
import type { ReadyTask } from '../../../board/builds.js';
import { readState } from '../design/designFiles.js';
import { newestPlan, readPlan, readSpec } from './planFiles.js';

// The plan of a build, made from the tasks in Backlog: each is one feature.

const MAX_TITLE = 60;
const MAX_NOTICE = 160;
// A task with more lines than this, or with a sketch, gets an agent that plans it first.
const FEW_LINES = 5;

function short(text: string, max: number) {
  const line = oneLine(text);
  if (line.length <= max) return line;
  const cut = line.slice(0, max - 3);
  return `${cut.slice(0, cut.lastIndexOf(' ') > max / 2 ? cut.lastIndexOf(' ') : cut.length)}...`;
}

const slugOf = (text: string) =>
  text
    .normalize('NFKD')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .slice(0, 40)
    .replace(/^-+|-+$/g, '') || 'build';

function free(id: string, taken: (id: string) => boolean) {
  let n = 1;
  while (taken(n === 1 ? id : `${id}-${n}`)) n++;
  return n === 1 ? id : `${id}-${n}`;
}

const linesOf = (text: string) => text.split('\n').filter((l) => l.trim());
const isSmall = (t: ReadyTask) => !t.sketches && linesOf(t.text).length <= FEW_LINES;
const plain = (line: string) => line.replace(/^\s*(?:#+|[-*+]|\d+[.)])\s+/, '').replaceAll('**', '');

function partsOf(tasks: ReadyTask[]) {
  const ids: string[] = [];
  return tasks.map((t) => {
    // build.md is the file with what holds for all of them.
    const id = free(slugOf(t.title), (x) => x === 'build' || ids.includes(x));
    ids.push(id);
    return {
      id,
      card: t.id,
      name: short(t.title, MAX_NAME),
      notice: short(plain(linesOf(t.text)[0]), MAX_NOTICE),
      spec: t.text,
      ...(isSmall(t) && { one_task: true }),
    };
  });
}

function titleOf([first, ...rest]: ReadyTask[]) {
  if (!rest.length) return first.title;
  const same = rest.every((t) => t.project === first.project) && first.project;
  return same || `${short(first.title, 40)} and ${rest.length} more`;
}

// A plan of this chat that has not started is written again, so there is one to start.
export function planOf(cwd: string, sessions: (string | null | undefined)[], tasks: ReadyTask[], check?: string) {
  const title = short(titleOf(tasks), MAX_TITLE);
  const last = newestPlan(cwd, sessions);
  const taken = (slug: string) => Boolean(readPlan(cwd, slug) || readState(cwd, slug) || readSpec(cwd, slug) !== null);
  const slug = last && !last.started ? last.plan.slug : free(slugOf(title), taken);
  return { slug, title, parts: partsOf(tasks), untouched: [], ...(check && { check }) };
}
