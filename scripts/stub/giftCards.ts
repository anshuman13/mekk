// The pull request of the sketches: Alan asks you to review "Sell gift cards".
import { withPatch } from '../../server/src/integrations/pulls/detail';
import type { Finding, PullRequest, PullRequestDetail } from '../../shared/protocol';

const HOUR = 3_600_000;
const ago = (hours: number) => new Date(Date.now() - hours * HOUR).toISOString();
const oid = (hash: string) => hash.padEnd(40, '0');
const RUN = 'https://github.com/o/r/actions/runs/77/job';

let state = new Set<string>();
export const resetGift = () => {
  state = new Set();
};
export const setGift = (words: string[]) => {
  state = new Set([...state, ...words]);
};

export const giftPull = (): Partial<PullRequest> => ({
  author: 'Alan',
  mine: state.has('mine'),
  reviewRequested: !state.has('mine'),
  checks: state.has('checks') ? 'failure' : 'success',
  review: state.has('mine') ? 'APPROVED' : 'REVIEW_REQUIRED',
  additions: 190,
  deletions: 13,
  sha: giftDetail().sha,
});

const times = (n: number, line: (i: number) => string) => Array.from({ length: n }, (_, i) => line(i));
const added = (path: string, lines: string[]) =>
  [
    `diff --git a/${path} b/${path}`,
    'new file mode 100644',
    '--- /dev/null',
    `+++ b/${path}`,
    `@@ -0,0 +1,${lines.length} @@`,
    ...lines.map((l) => `+${l}`),
    '',
  ].join('\n');
const changed = (path: string, hunks: string[]) =>
  [`diff --git a/${path} b/${path}`, `--- a/${path}`, `+++ b/${path}`, ...hunks, ''].join('\n');

const giftCard = [
  "import { cards } from '../shop';",
  '',
  '// A card is a code and an amount.',
  'export async function sell(amount) {',
  '  const code = newCode();',
  '  await cards.add({ code, amount });',
  '  return code;',
  '}',
  '',
  'const LETTERS = [',
  ...times(84, (i) => `  '${String.fromCharCode(65 + (i % 26))}${i}',`),
  '];',
  'const newCode = () => LETTERS[Math.floor(Math.random() * LETTERS.length)];',
];

const checkout = () => [
  '@@ -8,6 +8,8 @@',
  ' ',
  ' // Pays with what is left on the card.',
  ' async function pay(code, price) {',
  '   const card = await cards.get(code);',
  '   const used = min(card.left, price);',
  '+  await cards.take(code, used);',
  '+  return price - used;',
  ' }',
  '@@ -35,16 +37,40 @@ export async function checkout(cart) {',
  ' ',
  ' export async function checkout(cart) {',
  '   const price = sum(cart);',
  ...(state.has('commits')
    ? ['+  if (!cart.code) return bill(price);', '+  // A card pays first.', '+  const code = cart.code;']
    : []),
  '   const card = await cards.get(code);',
  ...times(11, (i) => `-  old.step${i}(cart);`),
  '+',
  "+  if (!card) throw new Error('No card');",
  '   const used = min(card.left, price);',
  ...times(30, (i) => `+  steps.push(line(${i}, used));`),
  ' }',
];
const prices = [
  '@@ -20,4 +20,10 @@',
  ' export const prices = {',
  "-  card: 'NOK',",
  '-  least: 0,',
  ...times(8, (i) => `+  card${(i + 1) * 50}: ${(i + 1) * 50},`),
  ' };',
];

function diffOf() {
  const files = [
    added('src/shop/gift-card.ts', giftCard),
    changed('src/shop/checkout.ts', checkout()),
    changed('src/shop/prices.ts', prices),
    added(
      'tests/gift-card.test.ts',
      times(52, (i) => `expect(await sell(${i})).toBeTruthy();`),
    ),
  ];
  if (state.has('long'))
    files.push(
      added(
        'tests/test-cards.json',
        times(92_000, (i) => `  "card-${i}": { "left": ${(i % 9) * 50} },`),
      ),
    );
  if (state.has('many'))
    for (const [folder, n] of [
      ['src/shop', 11],
      ['src/checkout', 9],
      ['src/mail', 6],
      ['tests', 8],
    ] as const)
      files.push(
        ...times(n, (i) =>
          added(
            `${folder}/part-${i}.ts`,
            times(5 + i, (l) => `export const v${l} = ${l};`),
          ),
        ),
      );
  return files.join('');
}

const COMMITS = [
  { oid: oid('aaa1111'), message: 'Add the table for cards', author: 'Alan', at: ago(30) },
  { oid: oid('aaa2222'), message: 'Sell gift cards in the shop', author: 'Alan', at: ago(26) },
  { oid: oid('aaa3333'), message: 'Pay with a gift card', author: 'Alan', at: ago(2) },
];
const LATER = [
  { oid: oid('bbb1111'), message: 'Say when the code is wrong', author: 'Alan', at: ago(0) },
  { oid: oid('bbb2222'), message: 'Bill what is left', author: 'Alan', at: ago(0) },
];

export function giftDetail(): PullRequestDetail {
  const commits = state.has('commits') ? [...COMMITS, ...LATER] : COMMITS;
  const check = (name: string, i: number, now: 'success' | 'failure' | 'pending') => ({
    name,
    url: `${RUN}/${i}`,
    state: state.has('checks') ? now : ('success' as const),
  });
  return {
    sha: commits.at(-1)?.oid ?? '',
    body: 'Customers can buy a gift card in the shop and pay with it later. What is left on the card stays for the next time.',
    checks: [check('unit tests', 1, 'failure'), check('e2e', 2, 'pending'), check('lint', 3, 'success')],
    reviews: state.has('mine')
      ? [{ author: 'Grace', state: 'APPROVED', body: '', at: ago(3) }]
      : [
          {
            author: 'Linus',
            state: 'CHANGES_REQUESTED',
            body: 'The shop needs this before the holidays. Please split the mails into their own change.',
            at: ago(70),
          },
        ],
    commits,
    threads: [
      {
        id: 'T1',
        path: 'src/shop/gift-card.ts',
        line: 5,
        side: 'RIGHT',
        solved: false,
        outdated: false,
        first: 501,
        comments: [{ author: 'Grace', text: 'What happens when a code is typed wrong?', at: ago(27) }],
      },
      {
        id: 'T2',
        path: 'src/shop/prices.ts',
        line: 22,
        side: 'RIGHT',
        solved: true,
        outdated: false,
        first: 502,
        comments: [
          { author: 'Grace', text: 'Is 100 the smallest card?', at: ago(28) },
          { author: 'Alan', text: 'No, 50 is.', at: ago(27) },
        ],
      },
    ],
    ...withPatch(diffOf(), null),
  };
}

export const GIFT_FINDINGS: Finding[] = [
  {
    file: 'src/shop/checkout.ts',
    line: 42,
    summary: 'A wrong code stops the payment. It should say so and go on.',
    weight: 'serious',
  },
  { file: 'src/shop/gift-card.ts', line: 5, summary: 'Two cards can get the same code.', weight: 'serious' },
  { file: 'src/shop/mail.ts', line: 12, summary: 'The mail with the code is never sent.', weight: 'small' },
];
