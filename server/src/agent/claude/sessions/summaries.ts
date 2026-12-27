import type { ChatEvent } from '../../../../../shared/protocol.js';
import { listAll } from '../../allChats.js';
import { strategyOf } from '../../registry.js';
import type { Account } from '../../../../../shared/protocol.js';
import { errText } from '../../../../../shared/util.js';
import { homeAccount, isLimited, savedAccounts, verifyLimit } from '../accounts.js';
import { signInState } from '../signIn.js';
import { haiku } from '../haiku.js';
import { binnedIds } from './bin.js';
import { readSummaries, saveSummaries, type Summaries } from '../../summaryStore.js';

const EVERY = 30 * 60_000;
const IDLE = 2 * 3600_000;
const PER_PASS = 5;
const EXCERPT = 4000;
const MAX_LINE = 120;
const TIMEOUT = 60_000;

type Chat = { sessionId: string; lastModified: number };

export function pickChats<T extends Chat>(chats: T[], summaries: Summaries, skip: Set<string>, now = Date.now()) {
  return chats
    .filter(
      (c) =>
        !skip.has(c.sessionId) && now - c.lastModified >= IDLE && c.lastModified > (summaries[c.sessionId]?.at ?? 0),
    )
    .sort((a, b) => b.lastModified - a.lastModified)
    .slice(0, PER_PASS);
}

export function excerptOf(events: ChatEvent[]) {
  const lines = events.flatMap((e) => {
    if (e.kind === 'user') return [`User: ${e.text}`];
    return e.kind === 'assistant' && !e.parent ? [`Assistant: ${e.text}`] : [];
  });
  return lines.join('\n').slice(-EXCERPT);
}

export const summaryPrompt = (firstPrompt: string, excerpt: string) =>
  [
    `Write one plain line under ${MAX_LINE} characters saying what this chat did or decided. No quotes, no markdown, no em dash, no preamble.`,
    '',
    `First prompt: ${firstPrompt.replace(/\s+/g, ' ').trim().slice(0, 300)}`,
    '',
    'End of the chat:',
    excerpt,
  ].join('\n');

const oneLine = (text: string) => text.replace(/\s+/g, ' ').trim().slice(0, MAX_LINE);

// What a chat said goes only to the account it is on, so the chats of one that is full or signed out wait for a later pass.
export async function withRoom<T extends { sessionId: string; cwd?: string | null }>(
  chats: T[],
  room: (a: Account) => Promise<boolean>,
) {
  const saved = savedAccounts();
  const on = chats.map((x) => ({ x, account: saved[x.sessionId] ?? (x.cwd ? homeAccount(x.cwd) : 'main') }));
  const free = new Set<Account>();
  for (const a of new Set(on.map((o) => o.account))) if (await room(a)) free.add(a);
  return on.filter((o) => free.has(o.account)).map(({ x, account }) => ({ ...x, account }));
}

const hasRoom = async (a: Account) => signInState(a) === 'in' && !(await verifyLimit(a));

// An empty or failed answer is saved as an empty summary, so the chat is not retried until it changes.
// Summaries are kept as each chat finishes, so a limit or a refused sign-in only leaves the rest for the next pass.
async function summarisePass(running: Set<string>) {
  const [list, bin, summaries] = await Promise.all([listAll(), binnedIds(), readSummaries()]);
  const skip = new Set([...running, ...bin]);
  for (const x of pickChats(await withRoom(list, hasRoom), summaries, skip)) {
    const { account } = x;
    const events = await strategyOf(x.sessionId)
      .transcripts.read(x.sessionId)
      .catch(() => null);
    const text = oneLine(
      await haiku(summaryPrompt(x.firstPrompt ?? '', excerptOf(events ?? [])), account, TIMEOUT).catch((err) => {
        if (isLimited(account) || /\/login|authenticat/i.test(errText(err))) throw err;
        return '';
      }),
    );
    await saveSummaries({ [x.sessionId]: { text, at: Date.now() } });
  }
}

let busy = false;

export function startSummaries(running: () => Set<string>) {
  setInterval(() => {
    if (busy) return;
    busy = true;
    void summarisePass(running())
      .catch(() => {
        // A failed pass is tried again on the next tick.
      })
      .finally(() => {
        busy = false;
      });
  }, EVERY).unref();
}
