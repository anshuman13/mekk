import { waitsHead, waitsText } from '../../../../shared/chat/waitingWords.js';
import { askKind, type Button } from './asks.js';
import { keyOf, type WaitingRow } from './rows.js';

// A chat of another Mac as a card of Home and of the thread. row and request name it for POST /api/waiting/press.
// buttons: the main one last, after Later. code: the detail is what Allow would run.
export type OtherCard = Pick<WaitingRow, 'chat' | 'title' | 'mac' | 'detail'> & {
  from: string;
  row: string;
  request: string;
  head: string;
  text: string;
  code?: true;
  buttons: Omit<Button, 'reply'>[];
};

// The first answer is the main one. Your own words are written in the chat.
function buttonsOf(r: WaitingRow, plan: boolean): OtherCard['buttons'] {
  const picks = r.buttons.filter((b) => b.id.startsWith('pick:'));
  if (picks.length) return picks.reverse();
  const open = { id: 'open', label: plan ? 'Read the plan' : 'Open chat', open: true as const };
  return r.buttons.map((b) => (b.open || b.reply ? open : b));
}

export function cardOf(r: WaitingRow, from: string): OtherCard {
  const kind = askKind(r);
  return {
    chat: r.chat,
    title: r.title,
    mac: r.mac,
    from,
    row: keyOf(r),
    request: r.id,
    head: waitsHead(r.title, kind),
    text: `On ${r.mac}. ${waitsText(kind, r.text)}`,
    ...(r.detail && { detail: r.detail }),
    ...(r.buttons.some((b) => b.id === 'deny') && { code: true as const }),
    buttons: buttonsOf(r, kind === 'plan'),
  };
}
