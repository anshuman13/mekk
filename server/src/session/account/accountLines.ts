import path from 'node:path';
import type { ChatEvent } from '../../../../shared/protocol.js';
import { readJsonSync, writeJsonSync } from '../../../../shared/node/json.js';
import { withoutKeys } from '../../../../shared/util.js';
import { STATE_DIR } from '../../config.js';
import { log } from '../../log.js';

// "Went on at 12:10" and "From here on Personal". No transcript holds them, so Mekk keeps them, by session.
// The apps know them by `account:` before their id and never fold them away.
// free: only on a move, whether the own account had room when you chose another one, so it can't be back.
// told: the box says nothing about the account: under an answer of Mordin, which account gave it, or on a move whose
// line over the box you closed.
type Line = { id: string; text: string; at: number; free?: boolean; told?: true };

const KEEP = 200;
const FILE = path.join(STATE_DIR, 'chat-account-lines.json');
const read = () => readJsonSync<Record<string, Line[]>>(FILE, {});

function write(all: Record<string, Line[]>) {
  try {
    writeJsonSync(FILE, all);
  } catch (err) {
    log('chat', 'could not save which account a chat went on with', err);
  }
}

export const linesOf = (session: string | null) => (session && read()[session]) || [];

export function saveLines(session: string, lines: Line[]) {
  const all = read();
  write({ ...all, [session]: [...(all[session] ?? []), ...lines].slice(-KEEP) });
}

export function changeLine(session: string, line: Line) {
  const all = read();
  write({ ...all, [session]: (all[session] ?? []).map((l) => (l.id === line.id ? line : l)) });
}

export function dropLine(session: string, id: string) {
  const all = read();
  write({ ...all, [session]: (all[session] ?? []).filter((l) => l.id !== id) });
}

export function forgetAccountLines(sessions: string[]) {
  const all = read();
  if (sessions.some((s) => s in all)) write(withoutKeys(all, sessions));
}

export const asEvent = ({ id, text, at }: Line): ChatEvent => ({ id, kind: 'system', text, at });
