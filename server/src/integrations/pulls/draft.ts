// Your review of a pull request until it is sent: what you read, your comments and your text. It is kept on this
// server, so you can begin on the phone and finish on the Mac.
import { randomUUID } from 'node:crypto';
import os from 'node:os';
import path from 'node:path';
import { z } from 'zod';
import { jsonFile } from '../../../../shared/node/json.js';
import type { PullEvent, PullRequestDetail, PullReview, PullSide } from '../../../../shared/protocol.js';
import { hasLines, patchLines, splitPatch } from './patch.js';

// biome-ignore lint/style/noProcessEnv: tests keep their reviews in a folder of their own
const DIR = process.env.AGENTVIEW_PULLS_DIR ?? path.join(os.homedir(), '.mekk');
const KEEP = 30 * 24 * 60 * 60_000;

type Hashes = Record<string, string>;
export type KeptComment = {
  id: string;
  path: string;
  line: number;
  side: PullSide;
  quote: string;
  text: string;
  reply?: string;
  finding?: string;
  gone?: true;
  // The line was in the change when you wrote it.
  had?: true;
};
type AskedAgent = { at: number; chat: string; session: string | null };
// What went to GitHub without an answer. It may have landed, so it is looked for there before a second try.
export type Tried = {
  event: PullEvent;
  sha: string;
  // What you wrote, and that with the comments that have no line.
  text: string;
  body: string;
  at: number;
  comments: Record<string, string>;
};
export type Draft = {
  changed: number;
  // The commit you read last, with the files it had. The comments are on its lines.
  seen?: { sha: string; files: Hashes };
  // The files that were different when you went on to newer commits. They stand first.
  first?: string[];
  opened: Hashes;
  read: Hashes;
  text: string;
  comments: KeptComment[];
  asked?: AskedAgent;
  tried?: Tried;
  failed?: NonNullable<PullReview['failed']>;
  sent?: NonNullable<PullReview['sent']>;
};
type Stored = Record<string, Record<string, Draft>>;

const store = jsonFile<Stored>(path.join(DIR, 'pull-reviews.json'), {});

export const noDraft = (): Draft => ({ changed: 0, opened: {}, read: {}, text: '', comments: [] });

export const readDraft = async (repo: string, n: string) => (await store.read())[repo]?.[n] ?? noDraft();

const young = (all: Stored, now: number): Stored =>
  Object.fromEntries(
    Object.entries(all).flatMap(([repo, drafts]) => {
      const kept = Object.entries(drafts).filter(([, d]) => now - d.changed < KEEP);
      return kept.length ? [[repo, Object.fromEntries(kept)]] : [];
    }),
  );

export async function updateDraft(repo: string, n: string, to: (d: Draft) => Draft, now = Date.now()) {
  const all = await store.update((cur) => {
    const next = { ...to(cur[repo]?.[n] ?? noDraft()), changed: now };
    return young({ ...cur, [repo]: { ...cur[repo], [n]: next } }, now);
  });
  return all[repo][n];
}

const hashes = (d: PullRequestDetail): Hashes => Object.fromEntries(d.files.map((f) => [f.path, f.hash ?? '']));

// The files that are not as they were in the commit you read last.
export const changedFiles = (draft: Draft, d: PullRequestDetail) =>
  draft.seen && draft.seen.sha !== d.sha
    ? d.files.filter((f) => draft.seen?.files[f.path] !== f.hash).map((f) => f.path)
    : [];

const patchOf = (d: PullRequestDetail, file: string) => splitPatch(d.diff).find((p) => p.path === file)?.text ?? '';

// The nearest line with the same text on the same side, else it stays where it was and is gone.
export function moved(c: KeptComment, patch: string): KeptComment {
  const { gone: _, ...rest } = c;
  const near = patchLines(patch)
    .filter((l) => l.side === c.side && l.text === c.quote)
    .sort((a, b) => Math.abs(a.line - c.line) - Math.abs(b.line - c.line))[0];
  return near ? { ...rest, line: near.line, had: true } : { ...rest, gone: true };
}

// A reply belongs to its thread, wherever the line is.
const place = (c: KeptComment, d: PullRequestDetail) => (c.reply ? c : moved(c, patchOf(d, c.path)));

// You go on with these commits: your comments move with their lines.
export function nowSeen(draft: Draft, d: PullRequestDetail): Draft {
  if (draft.seen?.sha === d.sha) return draft;
  return {
    ...draft,
    ...(draft.seen && { first: changedFiles(draft, d), comments: draft.comments.map((c) => place(c, d)) }),
    seen: { sha: d.sha, files: hashes(d) },
  };
}

const file = { path: z.string().min(1), hash: z.string() };
const sha = z.string().optional();
const BODY = {
  mark: z.object({ ...file, as: z.enum(['opened', 'read', 'unread']), sha }),
  seen: z.object({ sha: z.string() }),
  text: z.object({ text: z.string(), sha }),
  comment: z.object({
    id: z.string().optional(),
    path: z.string().optional(),
    line: z.number().int().optional(),
    side: z.enum(['LEFT', 'RIGHT']).optional(),
    quote: z.string().optional(),
    text: z.string().trim().min(1),
    reply: z.string().optional(),
    finding: z.string().optional(),
    sha,
  }),
  uncomment: z.object({ id: z.string() }),
};
export type DraftAct = keyof typeof BODY;
export const isDraftAct = (a: unknown): a is DraftAct => typeof a === 'string' && Object.hasOwn(BODY, a);

const without = (all: Hashes, name: string) => Object.fromEntries(Object.entries(all).filter(([k]) => k !== name));

function mark(draft: Draft, m: z.infer<typeof BODY.mark>, d: PullRequestDetail): Draft {
  if (m.as === 'unread') return { ...draft, read: without(draft.read, m.path), opened: without(draft.opened, m.path) };
  const opened = { ...draft.opened, [m.path]: m.hash };
  // A picture has no last line to reach.
  const read = m.as === 'read' || !hasLines(patchOf(d, m.path));
  return { ...draft, opened, ...(read && { read: { ...draft.read, [m.path]: m.hash } }) };
}

type Written = z.infer<typeof BODY.comment>;

function placed(made: KeptComment, c: Written, draft: Draft, d: PullRequestDetail): KeptComment {
  if (made.reply) return made;
  // A finding can be about a line that does not change.
  if (c.quote === undefined) return { ...made, gone: true };
  // You read older commits, and the comments move together once you go on.
  if (draft.seen && draft.seen.sha !== d.sha && c.sha === draft.seen.sha) return { ...made, had: true };
  return place(made, d);
}

function comment(draft: Draft, c: Written, d: PullRequestDetail): Draft {
  if (draft.comments.some((o) => o.id === c.id))
    return { ...draft, comments: draft.comments.map((o) => (o.id === c.id ? { ...o, text: c.text } : o)) };
  if (!c.path) throw new Error('This comment is no longer in your review');
  const made: KeptComment = {
    id: c.id ?? randomUUID(),
    path: c.path,
    line: c.line ?? 0,
    side: c.side ?? 'RIGHT',
    quote: c.quote ?? '',
    text: c.text,
    ...(c.reply && { reply: c.reply }),
    ...(c.finding && { finding: c.finding }),
  };
  return { ...draft, comments: [...draft.comments, placed(made, c, draft, d)] };
}

// Each write changes one thing, so the phone and the Mac do not write over each other.
export function changeDraft(draft: Draft, act: DraftAct, body: unknown, d: PullRequestDetail): Draft {
  if (act === 'seen') {
    if (BODY.seen.parse(body).sha !== d.sha) throw new Error('There are commits you have not seen');
    return nowSeen(draft, d);
  }
  if (act === 'uncomment') {
    const { id } = BODY.uncomment.parse(body);
    return { ...draft, comments: draft.comments.filter((c) => c.id !== id) };
  }
  const given = BODY[act].parse(body);
  const begun = !draft.seen && given.sha === d.sha ? nowSeen(draft, d) : draft;
  if (act === 'mark') return mark(begun, given as z.infer<typeof BODY.mark>, d);
  if (act === 'text') return { ...begun, text: (given as z.infer<typeof BODY.text>).text };
  return comment(begun, given as Written, d);
}
