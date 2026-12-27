import type { Database } from 'bun:sqlite';
import { ask } from '../core/claude.js';
import type { Profile } from '../core/db.js';
import { logError, serial } from '../core/once.js';
import { applyChanges } from '../core/sync.js';
import {
  type Pending,
  type Run,
  lock,
  looksAgain,
  markFailed,
  readTranscripts,
  saveNotes,
  summaryFromNotes,
} from './transcripts.js';
import { whyOf } from './why.js';

// The kinds of summary (shared/fixtures/summary-template.json).
const KINDS = ['default', 'one_on_one', 'standup', 'interview', 'planning'];
export const isKind = (v: unknown): v is string => typeof v === 'string' && KINDS.includes(v);

export class NotFound extends Error {}
export class NoNotes extends Error {}
export class Stopped extends Error {}
// Its text is for the page.
export class LookFailed extends Error {}

export type Wish = { instructions?: string; format?: string; notes?: boolean };
type Row = Pending & { notes: string | null; summary: string | null; transcript: string | null };
type Look = { meeting: string; stop: AbortController; saved: Promise<number> };

const looks = new Map<string, Look>();

const rowOf = (db: Database, profile: Profile, id: string) =>
  db
    .prepare(
      "SELECT id, title, starts_at, ends_at, room_me, notes, summary, transcript FROM meetings WHERE profile = ? AND id = ? AND deleted = 0 AND id LIKE 'cal:%'",
    )
    .get(profile, id) as Row | null;

// A read that worked and found nothing takes back an earlier reason, which no longer holds.
function foundNothing(db: Database, profile: Profile, id: string) {
  const m = rowOf(db, profile, id);
  if (!m || m.summary) return;
  const now = Date.now();
  const transcript = m.transcript === 'failed' ? (looksAgain(db, profile, m, now) ? 'waiting' : 'missing') : null;
  const fields = { why: null, ...(transcript && { transcript }) };
  applyChanges(db, [{ table: 'meetings', id, profile, updated_at: now, fields }]);
}

async function look(db: Database, profile: Profile, m: Row, wish: Wish, signal: AbortSignal, run: Run) {
  try {
    if (wish.notes) {
      const notes = await summaryFromNotes(profile, m, wish.instructions ?? '', run, signal);
      return saveNotes(db, profile, [notes], Date.now(), { format: wish.format, transcript: 'notes' });
    }
    const { saved, found } = await readTranscripts(db, profile, [m], { ...wish, signal, run });
    if (!found.size) foundNothing(db, profile, m.id);
    return saved;
  } catch (err) {
    if (signal.aborted) throw new Stopped('Stopped');
    logError(`transcripts ${profile} ${m.id}`, err);
    const { why, full } = whyOf(profile, err);
    if (!rowOf(db, profile, m.id)?.summary) markFailed(db, profile, m, { why, full });
    throw new LookFailed(why);
  }
}

// Looks for one meeting's recording now, or writes its summary from my notes. Answers how many changes it saved, 0 when
// there was nothing to find. The same wish twice is one look.
export function syncTranscript(db: Database, profile: Profile, id: string, wish: Wish = {}, run: Run = ask) {
  const m = rowOf(db, profile, id);
  if (!m) throw new NotFound('No calendar meeting with that id');
  // Another kind of a summary from my notes comes from my notes again.
  const notes = wish.notes || (m.transcript === 'notes' && !!wish.format);
  if (notes && !m.notes?.trim()) throw new NoNotes('This meeting has no notes');
  const meeting = `${profile}:${id}`;
  const key = `${meeting}:${notes}:${wish.format ?? ''}`;
  const running = looks.get(key);
  if (running) return running.saved;
  const stop = new AbortController();
  const { signal } = stop;
  const start = () =>
    signal.aborted ? Promise.reject(new Stopped('Stopped')) : look(db, profile, m, { ...wish, notes }, signal, run);
  // Notes are read without the account's documents, so they do not wait for the background run.
  const job = notes ? start() : serial(lock(profile), start);
  // Stop answers at once, also for a look that still waits for its turn or takes a while to end.
  const stopped = new Promise<never>((_, reject) =>
    signal.addEventListener('abort', () => reject(new Stopped('Stopped')), { once: true }),
  );
  const saved = Promise.race([job, stopped]).finally(() => looks.delete(key));
  looks.set(key, { meeting, stop, saved });
  return saved;
}

export function stopLook(profile: Profile, id: string) {
  const mine = [...looks.values()].filter((l) => l.meeting === `${profile}:${id}`);
  for (const l of mine) l.stop.abort();
  return mine.length;
}
