// What a review of the working tree found in the chat c1, from POST /stub/findings on. Leave it, Undo and Fix it work.
import { findingKey } from '../../server/src/session/build/findings';
import type { ReviewFindings } from '../../shared/protocol';

const FOUND: ReviewFindings['findings'] = [
  {
    file: 'src/label.ts',
    line: 26,
    summary: 'A price of 0 prints an empty label',
    failure:
      'When a bread has no price yet, the label prints without a number. The till then asks for the price by hand.',
    weight: 'serious',
    code: {
      start: 25,
      lines: [
        '  const price = bread.price',
        '  if (!price) return print(name, "")',
        '  return print(name, perKilo(price))',
        '}',
      ],
    },
  },
  {
    file: 'src/price.ts',
    line: 8,
    summary: 'The winter price stays after 31 March',
    failure: 'The price is read once when the till starts. A till that runs over the night keeps the winter price.',
    weight: 'serious',
    code: { start: 8, lines: ['const winter = isWinter(new Date())'] },
  },
  {
    file: 'src/footer.tsx',
    line: 12,
    summary: 'The same text stands in two files',
    failure: 'The footer and the page both write the line with the hours.',
    weight: 'small',
    code: { start: 12, lines: ['<p>Open until {close}</p>'] },
  },
];
const TARGET = 'uncommitted';
let at = 0;
const answered = new Set<string>();

export function findInChat() {
  at = Date.now();
  answered.clear();
  return inChat('c1');
}

export function inChat(chat: string): ReviewFindings | null {
  if (chat !== 'c1' || !at) return null;
  const findings = FOUND.filter((f) => !answered.has(findingKey(f)));
  return { repo: '/repo', target: TARGET, at, findings, done: FOUND.length - findings.length, chat };
}

export const inTree = (target: string) => (target === TARGET ? inChat('c1') : null);

// Null for what another review found.
export function answerInChat(act: string, body: string) {
  const { target, key } = JSON.parse(body || '{}') as { target?: string; key?: string };
  if (target !== TARGET) return null;
  for (const k of key ? [key] : FOUND.map(findingKey)) {
    if (act === 'restore') answered.delete(k);
    else answered.add(k);
  }
  return inChat('c1');
}
