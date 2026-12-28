import { randomUUID } from 'node:crypto';
import {
  CANCELED,
  CARD,
  columnOf,
  FIRST_COLUMN,
  linkChat,
  projectOf,
  type Column,
} from '../../../shared/board/board.js';
import { readParts } from '../../../shared/board/sketch.js';
import { featurePath } from '../../../shared/build/plan/spec.js';
import { sameAsk } from '../../../shared/chat/sameAsk.js';
import { errText } from '../../../shared/util.js';
import { hubPush, hubRows, type HubChange, type HubRow } from '../integrations/assistant.js';
import { log } from '../log.js';
import { lookAt } from '../session/build/design/designFiles.js';
import { profileOf } from '../settings.js';
import { designAt } from './sketch.js';

// Builds are made from the tasks in Backlog, and move them: In progress when the build starts, Done when it is built.

// text: what the user agreed on, with the path of each rough sketch in place of its line.
export type ReadyTask = { id: string; title: string; text: string; project: string | null; sketches: number };

const cardsOf = async (cwd: string) => {
  const profile = profileOf(cwd);
  return (await hubRows('items')).filter((r) => r.status === CARD && r.profile === profile);
};

const string = (value: unknown) => (typeof value === 'string' ? value : '');

async function ready(card: HubRow): Promise<ReadyTask> {
  const parts = await Promise.all(
    readParts(string(card.text), []).map(async (p) => {
      if (p.kind !== 'sketch') return p.text;
      const design = await designAt({ card: card.id, slug: p.slug, screen: p.screen });
      const last = design?.versions.at(-1);
      return design && last
        ? `Rough sketch of ${p.name}: ${lookAt(design.cwd, p.slug, p.screen, last.version)}`
        : p.text;
    }),
  );
  return {
    id: card.id,
    title: string(card.title).trim(),
    text: parts.join('\n').trim(),
    project: projectOf(string(card.group_name)),
    sketches: readParts(string(card.text), []).filter((p) => p.kind === 'sketch').length,
  };
}

// The tasks in the order they were asked for. Only what the user has agreed on is in Backlog.
export async function readyTasks(cwd: string, ids: string[]) {
  const cards = await cardsOf(cwd);
  const found = [...new Set(ids)].map((id) => {
    const card = cards.find((c) => c.id === id);
    if (!card) throw new Error(`the Board has no task ${id}`);
    const name = string(card.title).trim();
    if (columnOf(string(card.board)) !== 'planned')
      throw new Error(
        `"${name}" is not in Backlog. Work it out with the user first, and put it there when they say yes`,
      );
    if (!name || !string(card.text).trim()) throw new Error(`"${name || id}" does not say what to build`);
    return card;
  });
  return Promise.all(found.map(ready));
}

const push = (rows: { id: string; profile: HubRow['profile']; fields: HubChange['fields'] }[]) =>
  hubPush(rows.map((r) => ({ table: 'items', updated_at: Date.now(), ...r })));

// The Board is not worth stopping a build for.
const quietly = (what: string, run: () => Promise<unknown>) =>
  run().catch((err) => log('board', `${what}: ${errText(err)}`));

type Built = { id: string; card?: string };

// A task that was canceled meanwhile stays canceled.
async function move(
  cwd: string,
  features: Built[],
  board: Column,
  more: (c: HubRow, f: Built) => HubChange['fields'] = () => ({}),
) {
  const cards = await cardsOf(cwd);
  const rows = features.flatMap((f) => {
    const card = f.card && cards.find((c) => c.id === f.card);
    return card && columnOf(string(card.board)) !== CANCELED
      ? [{ id: card.id, profile: card.profile, fields: { board, ...more(card, f) } }]
      : [];
  });
  if (rows.length) await push(rows);
}

// Its tasks show how far the feature is by the boxes in its file.
export const tasksStarted = (cwd: string, slug: string, features: Built[], session?: string | null) =>
  quietly('could not move the tasks of a build', () =>
    move(cwd, features, 'building', (card, f) => {
      const chats = session && linkChat(string(card.chats), session);
      return { repo: cwd, spec: featurePath(slug, f.id), ...(chats && { chats }) };
    }),
  );

export const tasksBuilt = (cwd: string, features: Built[]) =>
  quietly('could not move a task that is built', () => move(cwd, features, 'done'));

// What a review found and the feature works without. One the project has already is not added again.
export const addFound = (cwd: string, card: string | undefined, items: { title: string; text: string }[]) =>
  quietly('could not add what a review found', async () => {
    const cards = await cardsOf(cwd);
    const project = projectOf(string(cards.find((c) => c.id === card)?.group_name));
    const same = cards.filter((c) => projectOf(string(c.group_name)) === project);
    const fresh = items.filter((i) => !same.some((c) => sameAsk(string(c.title), i.title)));
    if (!fresh.length) return;
    await push(
      fresh.map(({ title, text }) => ({
        id: randomUUID(),
        profile: profileOf(cwd),
        fields: { status: CARD, board: FIRST_COLUMN, idea: 1, title, text, group_name: project, repo: cwd },
      })),
    );
  });
