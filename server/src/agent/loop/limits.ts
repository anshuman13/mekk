import type { Limit } from './types.js';

// Every limit of a turn. Times are in ms.
export const limits = {
  steps: 200,
  // In dollars.
  cost: 1,
  // For the replies whose cost is not told.
  tokens: 2_000_000,
  replyTokens: 64_000,
  // Without any part of an answer.
  silence: 600_000,
  // In a row.
  cutOffs: 3,
  emptyReplies: 2,
  wrongCalls: 5,
  // The same call with the same result.
  equalWarn: 3,
  equalStop: 5,
  // Of one request, after the first. The wait doubles from firstWait to longestWait.
  tries: 5,
  firstWait: 2000,
  longestWait: 60_000,
  // A provider that asks for a longer wait ends the turn.
  longestAsked: 600_000,
};
export type Limits = typeof limits;

// What the user reads when a limit ended the turn.
export function limitText(limit: Limit, l: Limits) {
  const why: Record<Limit, string> = {
    steps: `at the limit of ${l.steps} steps`,
    cost: `at the limit of $${l.cost} for one turn`,
    tokens: `at the limit of ${l.tokens.toLocaleString('en')} tokens for one turn`,
    cut: `because the reply was cut off at its longest length ${l.cutOffs + 1} times in a row`,
    empty: `because the model sent ${l.emptyReplies + 1} empty replies in a row`,
    wrong: `after ${l.wrongCalls} wrong tool calls in a row`,
    equal: `because the same tool call gave the same result ${l.equalStop} times`,
  };
  return `Stopped ${why[limit]}. Write Continue to go on.`;
}
