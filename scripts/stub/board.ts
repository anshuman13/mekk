// What waits on top of the Board, in the words of its sketch: a build with a question, one that was not built, one that
// is built, a plan, and a new idea. The first four open the chats of engine/chats.ts.
import type { BoardWait } from '../../shared/protocol';
import { inOrder } from '../../server/src/integrations/waiting/board';
import { putRows } from './hub';
import { card } from './hubRows';

const MINUTE = 60_000;
const WAITS: Record<BoardWait['kind'], Omit<BoardWait, 'kind' | 'at'>> = {
  question: {
    cards: ['card-hours'],
    head: 'Send the reminder mail has a question',
    text: 'When should the reminder go out?',
    button: 'Answer',
    chat: 'b3',
    run: 'b3-build1',
  },
  failed: {
    cards: ['card-hours'],
    head: 'Send the reminder mail was not built',
    text: 'The mail service refused the test mail.',
    button: 'See why',
    chat: 'b6',
    run: 'b6-build1',
  },
  built: {
    cards: ['card-prices'],
    head: 'Book a repair online is built',
    text: 'See what works now and how to try it.',
    button: 'Open it',
    chat: 'b4',
    run: 'b4-build1',
  },
  plan: {
    cards: ['card-training'],
    head: 'Winter prices has a plan',
    text: 'Read it before it starts.',
    button: 'Read the plan',
    chat: 'b1',
  },
};
const KINDS = Object.keys(WAITS) as BoardWait['kind'][];
export const BOARD_STATES = [...KINDS, 'idea', 'none'];

let rows: BoardWait[] = [];

// Some of BOARD_STATES. `none` clears them, and the idea too.
export function setBoard(body: string) {
  const words = body.split(/\s+/).filter(Boolean);
  if (!words.length || words.some((w) => !BOARD_STATES.includes(w))) return false;
  const at = Date.now() - MINUTE;
  rows = inOrder(KINDS.filter((k) => words.includes(k)).map((kind) => ({ kind, at, ...WAITS[kind] })));
  const idea = card('card-reminder', 'Remind the customer the day before', 'ideas', 4, {
    text: 'A mail the evening before, with the time and the address of the shop.',
    project: 'Opening hours',
  });
  const now = Date.now();
  if (words.includes('idea') || words.includes('none'))
    putRows([
      {
        table: 'items',
        id: idea.id,
        profile: 'work',
        updated_at: now,
        // Without an idea to show it is not on the Board at all.
        deleted: !words.includes('idea'),
        fields: { ...idea.fields, idea: words.includes('idea') ? 1 : null },
      },
    ]);
  return true;
}

// An opened build no longer waits.
export const boardOpened = (chat: string) => {
  rows = rows.filter((r) => r.chat !== chat || (r.kind !== 'built' && r.kind !== 'failed'));
};

export const boardWaits = () => ({ rows });
