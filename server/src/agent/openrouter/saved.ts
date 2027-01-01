import {
  appendFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  truncateSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { readJsonSync } from '../../../../shared/node/json.js';
import type { ChatEvent, Effort, SavedSession } from '../../../../shared/protocol.js';
import type { RouterChoice } from '../../../../shared/workspace/openrouter.js';
import { STATE_DIR } from '../../config.js';
import { closeCalls } from '../loop/calls.js';
import type { Message } from '../loop/types.js';
import { clipResult, wholeOutput } from '../steps.js';
import { commitOf } from '../transcriptText.js';
import type { MessageHit, Transcripts } from '../types.js';
import { withoutKey } from './settings.js';

// A saved chat is `<id>.jsonl`: one line for each thing that happened, and no line ever changes. The last info, choice,
// effort and review count. A turn that started and has no end was cut off by a crash.
type Line =
  | { info: Partial<SavedSession> }
  | { choice: RouterChoice }
  | { effort: Effort }
  | { event: ChatEvent }
  | { message: Message }
  | { start: string }
  | { end: string }
  | { review: boolean };

const OLD = "This chat was saved by an older version of Mekk and can't be opened. Start a new one.";
const BROKEN = "This OpenRouter chat can't be read.";
const UNKNOWN = 'Unknown tool outcome. Review workspace changes and use /clear before continuing.';
const CUT_OFF = 'Turn interrupted by restart. Check progress before continuing.';
const TITLE = 80;

const dir = path.join(STATE_DIR, 'openrouter-private', 'chats');
const valid = (id: string) => /^[a-f0-9-]{36}$/.test(id);
const file = (id: string) => path.join(dir, `${id}.jsonl`);
// Written until 1 Jan 2027, as one object.
const oldFile = (id: string) => path.join(dir, `${id}.json`);
const isSaved = (id: string) => valid(id) && existsSync(file(id));
const isOld = (id: string) => valid(id) && !existsSync(file(id)) && existsSync(oldFile(id));

const textOf = (lines: Line[]) => lines.map((line) => `${JSON.stringify(line)}\n`).join('');

// The whole lines. What comes after the last line break was cut off by a crash.
function linesOf(id: string) {
  if (isOld(id)) throw new Error(OLD);
  if (!isSaved(id)) throw new Error(BROKEN);
  return readFileSync(file(id), 'utf8').split('\n').slice(0, -1);
}

// Removes a line that was cut off, so the next one does not join it.
function repair(id: string) {
  const bytes = readFileSync(file(id));
  const end = bytes.lastIndexOf('\n') + 1;
  if (end < bytes.length) truncateSync(file(id), end);
}

function write(id: string, ...lines: Line[]) {
  // A chat that was deleted while it ran must not come back.
  if (!existsSync(file(id))) throw new Error('This chat was deleted');
  try {
    appendFileSync(file(id), withoutKey(textOf(lines)), { mode: 0o600 });
  } catch (error) {
    // A full disk can leave half a line.
    repair(id);
    throw error;
  }
}

// From the lines with the info and the last event only, as a list reads every chat.
function infoOf(id: string): SavedSession {
  const lines = linesOf(id);
  const info = Object.assign(
    {},
    ...lines.filter((l) => l.startsWith('{"info"')).map((l) => JSON.parse(l).info),
  ) as SavedSession;
  if (info.sessionId !== id) throw new Error(BROKEN);
  const last = lines.filter((l) => l.startsWith('{"event"')).at(-1);
  const at = last ? (JSON.parse(last).event as ChatEvent).at : 0;
  return {
    ...info,
    title: info.title || (info.firstPrompt ?? '').slice(0, TITLE),
    lastModified: Math.max(info.lastModified, at),
  };
}

type Content = {
  choice?: RouterChoice;
  effort?: Effort;
  events: ChatEvent[];
  messages: Message[];
  // The turn that has no end.
  open?: string;
  review: boolean;
};

function contentOf(id: string): Content {
  const chat: Content = { events: [], messages: [], review: false };
  for (const text of linesOf(id)) {
    const line = JSON.parse(text) as Line;
    if ('event' in line) chat.events.push(line.event);
    else if ('message' in line) chat.messages.push(line.message);
    else if ('start' in line) chat.open = line.start;
    else if ('end' in line) chat.open = undefined;
    else if (!('info' in line)) Object.assign(chat, line);
  }
  return chat;
}

const resultEvent = (id: string, text: string, stopped = false): ChatEvent => ({
  id: crypto.randomUUID(),
  kind: 'tool_result',
  toolUseId: id,
  ...clipResult(text),
  isError: stopped,
  ...(stopped && { stopped }),
  at: Date.now(),
});

// Ends the turn a crash cut off. A call that started and has no result may have done its work, so the chat is reviewed.
function recovered({ events, messages, open }: Content): Line[] {
  if (!open) return [];
  const results = new Map(messages.flatMap((m) => (m.role === 'tool' ? [[m.id, m.text] as const] : [])));
  const shown = new Set(events.flatMap((e) => (e.kind === 'tool_result' ? [e.toolUseId] : [])));
  const started = events.flatMap((e) => (e.kind === 'tool_use' && !shown.has(e.id) ? [e.id] : []));
  const unknown = started.filter((id) => !results.has(id));
  const closed = closeCalls(messages, 'Not run: Mekk restarted before it.').map((message) =>
    message.role === 'tool' && unknown.includes(message.id)
      ? { ...message, text: 'Unknown: Mekk restarted while this ran. Look at what it left before you go on.' }
      : message,
  );
  const text = unknown.length ? UNKNOWN : CUT_OFF;
  return [
    ...closed.map((message) => ({ message })),
    ...started.map((id) => ({ event: resultEvent(id, results.get(id) ?? 'Unknown', !results.has(id)) })),
    { event: { id: open, kind: 'result', isError: true, at: Date.now(), text } },
    ...(unknown.length ? [{ review: true }] : []),
    { end: open },
  ];
}

// An open chat. Each method writes its line at once.
export class SavedChat {
  readonly events: ChatEvent[];
  // The loop adds to these itself and calls `save`.
  readonly messages: Message[];
  choice?: RouterChoice;
  effort?: Effort;
  review: boolean;

  constructor(
    readonly id: string,
    private hasPrompt: boolean,
    { events, messages, choice, effort, review }: Content,
  ) {
    Object.assign(this, { choice, effort });
    this.events = events;
    this.messages = messages;
    this.review = review;
  }

  event(event: ChatEvent) {
    write(this.id, { event });
    this.events.push(event);
  }

  save(message: Message) {
    write(this.id, { message });
  }

  // A message of the user, also as it shows when it shows.
  say(text: string, event?: ChatEvent) {
    if (!this.hasPrompt) write(this.id, { info: { firstPrompt: event?.kind === 'user' ? event.text : text } });
    this.hasPrompt = true;
    if (event) this.event(event);
    const message: Message = { role: 'user', text };
    this.save(message);
    this.messages.push(message);
  }

  start(turn: string) {
    write(this.id, { start: turn });
  }

  end(turn: string, result: ChatEvent) {
    write(this.id, { event: result }, { end: turn });
    this.events.push(result);
  }

  setChoice(choice: RouterChoice) {
    write(this.id, { choice });
    this.choice = choice;
  }

  setEffort(effort: Effort) {
    write(this.id, { effort });
    this.effort = effort;
  }

  reviewed() {
    if (this.review) write(this.id, { review: false });
    this.review = false;
  }
}

function create(cwd: string, from?: Content): SavedChat {
  const id = crypto.randomUUID();
  const now = Date.now();
  const info = {
    sessionId: id,
    cwd,
    provider: 'openrouter' as const,
    gitBranch: null,
    title: '',
    createdAt: now,
    lastModified: now,
  };
  const content: Content = { ...from, events: from?.events ?? [], messages: from?.messages ?? [], review: false };
  const lines: Line[] = [
    { info },
    ...(content.choice ? [{ choice: content.choice }] : []),
    ...(content.effort ? [{ effort: content.effort }] : []),
    ...content.events.map((event) => ({ event })),
    ...content.messages.map((message) => ({ message })),
  ];
  mkdirSync(dir, { recursive: true, mode: 0o700 });
  writeFileSync(file(id), textOf(lines), { mode: 0o600 });
  return new SavedChat(id, false, content);
}

// A new chat, the saved one, or a copy of it.
export function openChat(cwd: string, resume?: string, fork = false): SavedChat {
  if (!resume) return create(cwd);
  const info = infoOf(resume);
  if (info.cwd !== cwd) throw new Error('OpenRouter workspace mismatch');
  let content = contentOf(resume);
  if (fork) {
    if (content.open) throw new Error('Wait for the turn to finish before forking');
    if (content.review) throw new Error('Review unknown tool outcome before forking');
    return create(cwd, content);
  }
  repair(resume);
  if (content.open) {
    write(resume, ...recovered(content));
    content = contentOf(resume);
  }
  return new SavedChat(resume, Boolean(info.firstPrompt), content);
}

function each<T>(read: (id: string) => T): T[] {
  if (!existsSync(dir)) return [];
  const ids = readdirSync(dir).flatMap((name) => (name.endsWith('.jsonl') ? [name.slice(0, -6)] : []));
  return ids.flatMap((id) => {
    try {
      return [read(id)];
    } catch {
      return [];
    }
  });
}

export const transcripts: Transcripts = {
  path: (id) => (isSaved(id) ? file(id) : isOld(id) ? oldFile(id) : null),
  list: async () => each(infoOf).sort((a, b) => b.lastModified - a.lastModified),
  read: async (id) => contentOf(id).events,
  output: async (id, toolUseId) => {
    const result = isSaved(id) && contentOf(id).messages.find((m) => m.role === 'tool' && m.id === toolUseId);
    return result ? wholeOutput(result.text) : null;
  },
  info: async (id) => {
    if (isOld(id)) return readJsonSync<{ info?: SavedSession }>(oldFile(id), {}).info ?? null;
    return isSaved(id) ? infoOf(id) : null;
  },
  rename: async (id, title) => {
    if (!isSaved(id)) return false;
    repair(id);
    write(id, { info: { title } });
    return true;
  },
  remove: async (id) => {
    if (!valid(id)) return;
    rmSync(file(id), { force: true });
    rmSync(oldFile(id), { force: true });
  },
  tail: async (id) =>
    contentOf(id)
      .events.flatMap((e) => ('text' in e ? [e.text] : []))
      .join('\n')
      .slice(-16000),
  firstCommit: async (id) => {
    for (const e of contentOf(id).events) {
      const commit = e.kind === 'tool_result' && !e.isError && commitOf(e.text);
      if (commit) return commit;
    }
    return null;
  },
  search: async (words, max) => {
    const wanted = words.map((w) => w.toLowerCase());
    const hits = each((id) =>
      contentOf(id).events.flatMap((e): MessageHit[] =>
        (e.kind === 'user' || e.kind === 'assistant') && wanted.every((w) => e.text.toLowerCase().includes(w))
          ? [{ sessionId: id, role: e.kind, text: e.text, at: new Date(e.at).toISOString() }]
          : [],
      ),
    ).flat();
    return hits.sort((a, b) => b.at.localeCompare(a.at)).slice(0, max);
  },
};
