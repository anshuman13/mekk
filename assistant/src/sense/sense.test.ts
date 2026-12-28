import { expect, it } from 'bun:test';
import { kept, type Matter } from './sense.js';

const things = ['pull:1', 'task:work:ada', 'task:work:grace'].map((key) => ({ key, line: key }));
const found = [{ ids: [1, 2], title: 'The rollout', why: 'It needs the change.' }];

it('puts nothing together again that I took apart', () => {
  const [matter] = kept(found, things, []);
  expect(matter.keys).toEqual(['pull:1', 'task:work:ada']);
  const apart: Matter = { ...matter, split: 1 };
  expect(kept(found, things, [apart])).toEqual([apart]);
  expect(kept([{ ...found[0], ids: [1, 2, 3] }], things, [apart])).toEqual([apart]);
});

it('takes only things that exist, each once', () => {
  expect(kept([{ ...found[0], ids: [1, 9] }, ...found, { ...found[0], ids: [2, 3] }], things, [])).toHaveLength(1);
});
