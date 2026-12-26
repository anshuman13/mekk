import type { Answered } from '../../../../shared/chat/answeredBy.js';

const KEPT = 200;
const answers = new Map<string, Answered>();

// How the last requests ended, so a late press can say it. The first answer counts, and one that was answered also goes.
export function noteAnswered(id: string, how: Answered) {
  if (answers.has(id) && (how.how === 'gone' || answers.get(id)?.how !== 'gone')) return;
  answers.set(id, how);
  if (answers.size > KEPT) answers.delete(answers.keys().next().value as string);
}

export const answeredOf = (id: string): Answered | null => answers.get(id) ?? null;
