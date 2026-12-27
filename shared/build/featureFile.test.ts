import { expect, it } from 'bun:test';
import { featureGroups, featureSketches, featureTasks, tickNext, withOneTask } from './featureFile.js';

const FILE = `# Refund button
A paid order has a button that asks for a refund.
- [ ] This is no task

## Sketches
- Order page (desktop): .mekk/designs/refunds/order.v2.sketch.json
- Order (phone): /Users/me/shop/.mekk/designs/refunds/order-phone.v1.sketch.json

## Tasks
- [x] The server says if an order can be refunded. \`canRefund\` in \`orders.ts\`, beside \`canCancel\`.
      Know: dates are kept in UTC.
- [ ] The button in \`OrderActions.tsx\`. With the existing \`ConfirmButton\`.
\`\`\`
- [ ] An example
\`\`\`
- [ ] The mail
`;

it('reads the tasks and ticks them in their order', () => {
  expect(featureTasks(FILE)).toEqual([
    { name: 'The server says if an order can be refunded', done: true },
    { name: 'The button in `OrderActions.tsx`', done: false },
    { name: 'The mail', done: false },
  ]);
  expect(featureTasks(tickNext(FILE)).map((t) => t.done)).toEqual([true, true, false]);
  expect(featureTasks(tickNext(tickNext(tickNext(FILE)))).every((t) => t.done)).toBe(true);
});

it('gives a feature without tasks one, and leaves a list alone', () => {
  expect(featureTasks(withOneTask('# Grey button\nIt is grey.', 'Grey button'))).toEqual([
    { name: 'Grey button', done: false },
  ]);
  expect(withOneTask(FILE, 'Refund button')).toBe(FILE);
});

it('reads the sketches, and names a line it cannot read', () => {
  expect(featureSketches(FILE)).toEqual({
    sketches: [
      { screen: 'order', name: 'Order page', app: 'desktop', slug: 'refunds', version: 2 },
      { screen: 'order-phone', name: 'Order', app: 'phone', slug: 'refunds', version: 1 },
    ],
  });
  expect(featureSketches('## Sketches\n- Order page: order.png')).toEqual({ problem: '- Order page: order.png' });
});

const GROUPS = `## Tasks
### Server
- [ ] The rule. \`rule.ts\`.
### Page
After: Server
- [ ] The button
- [ ] The mail
`;

it('reads the groups of the tasks, and ticks in one of them', () => {
  expect(featureGroups(GROUPS)).toEqual({
    groups: [
      { name: 'Server', after: [] },
      { name: 'Page', after: ['Server'] },
    ],
  });
  expect(featureGroups(FILE)).toEqual({ groups: [] });
  expect(featureTasks(tickNext(GROUPS, 'Page')).map((t) => t.done)).toEqual([false, true, false]);
  expect(featureTasks(GROUPS, 'Page').map((t) => t.name)).toEqual(['The button', 'The mail']);
});

it('says what is wrong with the groups', () => {
  const wrong = (text: string) => (featureGroups(text) as { problem: string }).problem;
  expect(wrong(GROUPS.replace('### Server\n', ''))).toBe('the task "The rule" stands in no group');
  expect(wrong(GROUPS.replace('### Server\n', '### Server\nAfter: Page\n'))).toContain('"Server" comes after "Page"');
  expect(wrong(GROUPS.replace('### Page', '### Server'))).toBe('two groups are called "Server"');
  expect(wrong(`${GROUPS}### Phone\n`)).toBe('the group "Phone" has no task');
});
