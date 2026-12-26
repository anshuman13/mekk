import { expect } from 'bun:test';
import answered from '../fixtures/answered-by.json';
import cases from '../fixtures/ask-preview.json';
import { each } from '../testEach';
import { answeredBy } from './answeredBy';
import { askPreview } from './askPreview';

each('what a request shows and whether that is all of it', cases, ({ tool, input, rows, width, ...c }) => {
  const { title, detail, complete } = c;
  expect(askPreview({ toolName: tool, input }, { rows, width })).toEqual({ title, detail, complete });
});

each('who answered it', answered, (c) => expect(answeredBy(c.answered)).toBe(c.expected));
