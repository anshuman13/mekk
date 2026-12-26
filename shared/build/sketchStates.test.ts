import { expect, test } from 'bun:test';
import { stateKinds } from './sketchStates';

test('a state is of the kind its name says, else of the part it shows, and the first of a kind counts', () => {
  const states = [
    { name: 'No trips yet', page: [{ empty: { title: 'No trips' } }] },
    { name: 'Nothing found', page: [{ section: { body: [{ empty: {} }] } }] },
    { name: 'Could not load', page: [{ loading: 1 }, { failed: 'The trips did not load' }] },
    { name: 'Loading', page: [{ text: 'the word "empty": in a text' }] },
    { name: 'Chosen', page: [{ text: 'x' }] },
  ];
  expect([...stateKinds({ app: 'desktop', states })]).toEqual([
    ['filled', 'filled'],
    ['loading', 'loading'],
    ['no-trips-yet', 'empty'],
    ['could-not-load', 'failed'],
  ]);
});
