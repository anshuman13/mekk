import type { Database } from 'bun:sqlite';
import os from 'node:os';
import { createSdkMcpServer, type Options, type SDKMessage } from '@anthropic-ai/claude-agent-sdk';
import type { ask, connectedServers } from '../core/claude.js';
import type { Profile } from '../core/db.js';
import { slackConfig } from '../slack/run.js';
import type { verifyLimit } from '../../../server/src/agent/claude/accounts.js';
import { answeredWith } from '../../../shared/account.js';
import { MIN } from '../../../shared/time.js';
import { tellLines } from '../focus/tell.js';
import { type Hand, HAND_RULES, handTools } from './handoff.js';
import { lookupTools, readOpen } from './lookup.js';
import { aboutMoney, questionPrompt, rules } from './prompt.js';
import { history, type Question } from './rows.js';
import { type Seat, SignedOut, withRoom } from './seat.js';
import { checkedSources, FINANCE, type Named, type Source, sourcesTool } from './sources.js';
import { ALLOWED, guard, otherServers, STORED, stepOf } from './tools.js';

export const ANSWER_MS = 3 * MIN;
const MAX_TURNS = 20;

export type AnswerDeps = { ask: typeof ask; servers: typeof connectedServers; verify: typeof verifyLimit };

// note: which account answered in place of the own one, and what was missing.
type Answer = { answer: string; sources: Source[]; note: string | null };
type Handed = { handed: NonNullable<Hand['fields']> };

// What an answer and a longer job share.
export const options = (profile: Profile): Options => ({
  model: 'sonnet',
  effort: 'medium',
  cwd: os.tmpdir(),
  tools: profile === 'personal' ? ['WebSearch'] : [],
  env: { ENABLE_TOOL_SEARCH: 'false' },
});

export const noteOf = (profile: Profile, { away }: Seat) => away && answeredWith(profile, away);

function answerOptions(
  db: Database,
  profile: Profile,
  seat: Seat,
  named: Named[],
  hand: Hand,
  servers: string[],
): Options {
  const away = seat.away !== null;
  const allowed = away ? STORED : ALLOWED;
  const tools = [...lookupTools(db, profile), sourcesTool(named), ...handTools(hand)];
  const me = profile === 'work' && !away ? slackConfig()?.me : undefined;
  return {
    ...options(profile),
    maxTurns: MAX_TURNS,
    systemPrompt: `${rules(profile, Date.now(), away, me)}\n${HAND_RULES}\n${tellLines(db, profile)}`.trim(),
    mcpServers: { codex: createSdkMcpServer({ name: 'codex', tools }) },
    allowedTools: allowed[profile],
    disallowedTools: otherServers(profile, servers, allowed),
    canUseTool: guard(profile, allowed),
  };
}

export function readAssistant(
  m: Extract<SDKMessage, { type: 'assistant' }>,
  profile: Profile,
  onStep: (s: string) => void,
) {
  if (m.error === 'authentication_failed') throw new SignedOut(profile);
  for (const part of m.message.content) {
    const step = part.type === 'tool_use' ? stepOf(part.name, part.input) : null;
    if (step) onStep(step);
  }
}

export function resultText(m: Extract<SDKMessage, { type: 'result' }>) {
  if (m.subtype !== 'success' || m.is_error) throw new Error(`Ended with ${m.subtype}`);
  return m.result.trim();
}

async function run(
  db: Database,
  row: Question,
  seat: Seat,
  deps: AnswerDeps,
  signal: AbortSignal,
  onStep: (step: string) => void,
): Promise<Answer | Handed> {
  const { profile } = row;
  const { account } = seat;
  const named: Named[] = [];
  const hand: Hand = { fields: null };
  const opts = answerOptions(db, profile, seat, named, hand, await deps.servers(account));
  const prompt = questionPrompt(row.text, history(db, row, Date.now()), readOpen(db, profile, row.about));
  let results = '';
  let text = '';
  for await (const m of deps.ask(account, prompt, opts, ANSWER_MS, undefined, signal)) {
    if (hand.fields) return { handed: hand.fields };
    if (m.type === 'assistant') readAssistant(m, profile, onStep);
    if (m.type === 'user') results += JSON.stringify(m.message.content);
    if (m.type === 'result') text = resultText(m);
  }
  if (!text) throw new Error('Ended without an answer');
  return { answer: text, sources: checkedSources(db, profile, named, results), note: noteOf(profile, seat) };
}

export async function answer(
  db: Database,
  row: Question,
  deps: AnswerDeps,
  signal: AbortSignal,
  onStep: (step: string) => void,
): Promise<Answer | Handed> {
  if (aboutMoney(row.text))
    return { answer: 'Finance has that. I never read your amounts.', sources: [FINANCE], note: null };
  return withRoom(row.profile, deps.verify, (seat) => run(db, row, seat, deps, signal, onStep));
}
