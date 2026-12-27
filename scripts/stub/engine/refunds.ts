// The refunds of a made-up shop as data: the tasks in Backlog, what the Planner added to each when its turn came, what the
// agents said and how the build ended.
import type { ReadyTask } from '../../../server/src/board/builds';
import type { BuildNeeds, ChatEvent } from '../../../shared/protocol';
import type { StepOut } from '../../../server/src/session/build/engine/types';

const backlog = (id: string, title: string, text: string): ReadyTask => ({
  id: `card-${id}`,
  title,
  text,
  project: 'Refunds',
  sketches: 0,
});

// The last one is small enough to go without a Planner.
export const BACKLOG = [
  backlog(
    'button',
    'Refund button on the order page',
    `A paid order gets a button that asks for a refund.

- It shows until 30 days after they paid.
- An order that was never paid has no button.
- The last day to ask stands beside it.
- An order that was refunded says so in its place.
- Checkout and login stay as they are.`,
  ),
  backlog(
    'form',
    'Form to pick items and a reason',
    `They pick what comes back and say why.

- One item or the whole order.
- Without an item or a reason it says what is missing.
- When sending fails, what they wrote is still there.
- Photos are left out for now.
- Staff get it in their list.`,
  ),
  backlog(
    'list',
    'Refund list for staff',
    `Staff see every refund that waits, oldest first.

- Approve pays the money back to the same card, and pressing it twice pays once.
- Refuse closes the refund, and no money moves.
- Each answer can have a note for the customer.
- Staff approve every refund, also small ones.
- Reports are left out.`,
  ),
  backlog(
    'email',
    'Email when the money is sent',
    'The customer gets an email with the amount and when it arrives. It uses the mail setup the shop already has.',
  ),
];

// Under the title of its task.
type Planned = { decided: string[]; screens: string[]; tasks: string[] };
export const PLANNED: Record<string, Planned> = {
  [BACKLOG[0].title]: {
    decided: ['It sits under the items, because that is where people look at what they paid.'],
    screens: ['order'],
    tasks: [
      'Find the paid orders. `payments/orders.ts` has the date they were paid.',
      'The button and its last day. `order/page.tsx`, with the existing `Button`.',
    ],
  },
  [BACKLOG[1].title]: {
    decided: ['The first item is ticked when the order has only one.'],
    screens: ['form'],
    tasks: [
      'Pick items. `refund/form.tsx`, one row per item.',
      'Pick a reason and send. `refund/send.ts` puts it in the list of staff.',
      'Error messages. Each one stands at its own field.',
    ],
  },
  [BACKLOG[2].title]: {
    decided: ['A refund has a key that the payment provider knows, so a second try pays nothing.'],
    screens: ['list'],
    tasks: [
      '### The server',
      'Send the money back. `payments/refund.ts`, in test mode.',
      '### The page of staff',
      'After: The server',
      'The list page. `staff/refunds.tsx`, oldest first.',
      'Approve and refuse. `staff/answer.ts`, both on each row.',
      'Notes on a refund. A line for the customer with each answer.',
    ],
  },
};

type Row = [title: string, under: string, price: string];
const ITEMS: Row[] = [
  ['Desk lamp', '1 piece', '249 kr'],
  ['Notebook, pack of three', '1 piece', '80 kr'],
];
const rows = (all: Row[], more: object = {}) => ({
  list: { rows: all.map(([title, under, end]) => ({ title, under, end, ...more })) },
});
const side = (open: string) =>
  [
    ['Orders', 'package'],
    ['Refunds', 'discard'],
    ['Products', 'layers'],
  ].map(([name, icon]) => ({ name, icon, ...(name === open && { on: true }) }));
const desktop = (open: string, title: string, page: object[], states: { name: string; page: object[] }[] = []) => ({
  app: 'desktop',
  side: side(open),
  bar: { title },
  page,
  ...(states.length && { states }),
});
const main = (label: string) => ({ button: { label, look: 'primary' } });
const formParts = (more: object[] = []) => [
  { title: { title: 'What went wrong?', under: 'Order 1042' } },
  rows(ITEMS, { control: { switch: true } }),
  { field: { label: 'Reason', value: 'The lamp does not turn on' } },
  ...more,
  { row: [main('Send'), { button: { label: 'Cancel' } }] },
];
const refundsTitle = { title: { title: 'Refunds', under: 'Oldest first' } };

// The sketches of its screens, each a `.sketch.json`.
export const SKETCHES: Record<string, { name: string; sketch: object }> = {
  order: {
    name: 'Order page',
    sketch: desktop('Orders', 'Order 1042', [
      { title: { title: 'Order 1042', under: 'Paid 12 December, sent the day after' } },
      rows(ITEMS),
      { row: [main('Ask refund'), { text: 'Until 11 January' }] },
    ]),
  },
  form: {
    name: 'Refund form',
    sketch: desktop('Orders', 'Ask a refund', formParts(), [
      { name: 'failed', page: formParts([{ failed: 'The refund was not sent. What you wrote is still here.' }]) },
    ]),
  },
  list: {
    name: 'Refund list',
    sketch: desktop(
      'Refunds',
      'Refunds',
      [
        refundsTitle,
        rows([
          ['Order 1042', 'Desk lamp. It does not turn on', '249 kr'],
          ['Order 1038', 'Notebook, pack of three. Wrong colour', '80 kr'],
        ]),
        { row: [main('Approve'), { button: { label: 'Refuse' } }] },
      ],
      [
        {
          name: 'empty',
          page: [
            refundsTitle,
            {
              empty: { icon: 'discard', title: 'No refunds wait', text: 'A new one shows here when a customer asks.' },
            },
          ],
        },
        { name: 'loading', page: [refundsTitle, { loading: 4 }] },
        { name: 'failed', page: [refundsTitle, { failed: 'The refunds did not load. Nothing was paid back.' }] },
      ],
    ),
  },
};

export const CHECK = 'bun run check';

// What the Builder said of each piece, under its name.
export type Said = { summary: string; works?: string };
export const DID: Record<string, Said> = {
  'Find the paid orders': { summary: 'Orders know when they were paid.' },
  'The button and its last day': {
    summary: 'The button is gone after 30 days. The tests cover day 30 and day 31.',
    works: 'Ask for a refund on a paid order, up to 30 days after paying.',
  },
  'Pick items': { summary: 'Items can be ticked one by one or all at once.', works: 'Pick what comes back.' },
  'Pick a reason and send': {
    summary: 'The form takes a reason and sends the refund to staff.',
    works: 'Say why and send it.',
  },
  'Error messages': {
    summary: 'The form says what is missing, and keeps the text when sending fails.',
    works: 'See what is wrong next to the field.',
  },
  'Send the money back': {
    summary: 'A refund goes back to the same card in test mode. A second try with the same key pays nothing.',
  },
  'The list page': { summary: 'The page lists the refunds that wait, oldest first.' },
  'Approve and refuse': {
    summary: 'Approve pays the money back once, and Refuse closes the refund.',
    works: 'Approve or refuse a refund.',
  },
  'Notes on a refund': { summary: 'Staff can write a note with each answer.', works: 'Add a note for the customer.' },
  'Email when the money is sent': {
    summary: 'One test email arrived with the right amount.',
    works: 'Get an email when the money is sent.',
  },
};
export const FIXED: Said = { summary: 'What they wrote stays in the form when sending fails.' };

export const SHIPPING: BuildNeeds = {
  text: 'Pay back the shipping cost when only some items are returned?',
  example: 'The plan doesn’t say. Example: order of 329 kr with 49 kr shipping, one item of 80 kr comes back.',
  answers: [
    { text: 'Items only', result: 'Customer gets 80 kr. I would pick this.' },
    { text: 'Items and shipping', result: 'Customer gets 129 kr.' },
  ],
};
export const PASSWORD: BuildNeeds = {
  text: 'What is the password of the shop’s mail account?',
  example: 'The mail setup has a user name and no password, so no email can be sent.',
};

const BUG = 'When sending fails, the reason they wrote is gone. `send.ts` clears the form before it knows the answer.';
// Of the review of the form: the first round sends a bug back.
export const REVIEWS: Record<'clean' | 'bug' | 'decide', StepOut> = {
  clean: { findings: [], fixed: [], board: [], undecided: [] },
  bug: {
    findings: [{ serious: true, text: BUG }],
    fixed: ['The button said Submit, and the sketch says Send.', 'The reason box stood too close to its label.'],
    board: ['Add a photo to a refund'],
    undecided: [],
  },
  decide: {
    findings: [],
    fixed: ['Both answers were as loud. Approve is the main button now.'],
    board: [],
    undecided: ['Shall a refused refund be open for a new try? I would say yes, once.'],
  },
};
// The recap, with the features by their place in the build.
export const recapOf = (ids: string[], email: boolean): StepOut => ({
  parts: [
    {
      now: 'Customers can ask for a refund on their own order.',
      try: 'Open any paid order from the last 30 days.',
    },
    { now: 'One item or the whole order.', try: 'Press Ask refund on order 1042.' },
    { now: 'Staff approve or refuse, with a note.', try: '3 test refunds are waiting in the list.' },
    email
      ? { now: 'The customer gets an email with the amount.' }
      : { now: 'The text is ready. No email has been sent, because the mail password is missing.' },
  ].map((p, i) => ({ id: ids[i], ...p })),
  left: email ? [] : [{ title: 'Add the mail password', detail: 'Then one test email is sent and it is done.' }],
  unchecked: ['A refund to a real card'],
});

// What the build worked out at night, once all was built. Each is on the Board in Unrefined.
export const LOOK_FOR = 'Try the refunds as a customer and as staff, and work out what is awkward.';
export const IDEAS = ['Show the day in the refund list', 'Reasons in one report'];

// A second build of the running chat, from a spec without a plan or a drawing.
export const TERMS = {
  title: 'Terms page',
  path: '.mekk/specs/terms-page.md',
  text: `# Terms page
Goal: the terms say how refunds work.
Final check: \`bun run check\`

## Tasks
- [ ] Write the text about refunds
  Files: \`src/pages/terms.md\`
- [ ] Link to it from the footer
  Files: \`src/layout/footer.tsx\`
- [ ] Test that every footer link opens
  Files: \`src/layout/footer.test.ts\`
`,
  did: {
    1: { summary: 'The terms say that a refund can be asked for within 30 days.', works: 'Read the terms.' },
    2: { summary: 'The footer links to the terms on every page.', works: 'Open the terms from the footer.' },
    3: { summary: 'A test opens each footer link.' },
  } as Record<number, Said>,
};

// The conversations, each line with the minutes before now it was said. "me" is you.
type Line = [ago: number, who: 'me' | 'agent', text: string];
const ASKED = 'Customers should be able to ask for a refund themselves';
const READY =
  'The plan is ready: 4 features, one for each task in Backlog. The first three are sketched when their turn comes.';
const PHONE: [string, string] = [
  'Is the form usable on a phone?',
  'Yes. I opened it at phone width: the item list scrolls and Send stays visible. Long item names are cut after two lines.',
];
const QUIET: [string, string] = [
  'Make the button less loud',
  'That is a new small task in part 1, with a grey button. Shall I add it?',
];
export const TALKS: Record<'plan' | 'running' | 'question' | 'done' | 'night', Line[]> = {
  night: [
    [390, 'me', ASKED],
    [380, 'agent', READY],
  ],
  plan: [
    [14, 'me', ASKED],
    [6, 'agent', READY],
  ],
  running: [
    [62, 'me', ASKED],
    [52, 'agent', READY],
    [8, 'me', PHONE[0]],
    [7, 'agent', PHONE[1]],
    [3, 'me', QUIET[0]],
    [2, 'agent', QUIET[1]],
  ],
  question: [
    [66, 'me', ASKED],
    [56, 'agent', READY],
    [12, 'me', PHONE[0]],
    [11, 'agent', PHONE[1]],
    [7, 'me', QUIET[0]],
    [6, 'agent', QUIET[1]],
  ],
  done: [
    [216, 'me', ASKED],
    [206, 'agent', READY],
    [
      4,
      'agent',
      'You can use it now, apart from the email. Add the mail password and I send one test email to finish.\n\nI would look at the staff list first, because it moves money.',
    ],
  ],
};
export const talkEvents = (id: string, lines: Line[], now: number): ChatEvent[] =>
  lines.map(([ago, who, text], i) => {
    const at = now - ago * 60_000;
    const base = { id: `${id}-talk${i}`, text, at };
    return who === 'me' ? { ...base, kind: 'user' } : { ...base, kind: 'assistant', streaming: false };
  });
