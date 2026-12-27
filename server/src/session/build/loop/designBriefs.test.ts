import { describe, expect, it } from 'bun:test';
import pathCases from '../../../../../shared/fixtures/design-path.json' with { type: 'json' };
import screenCases from '../../../../../shared/fixtures/design-screens.json' with { type: 'json' };
import { each } from '../../../../../shared/testEach.js';
import { designPath, parseCompare, parseScreens } from './designBriefs.js';

each('designPath', pathCases, (c) => expect(designPath(c.screens)).toBe(c.path));
each('parseScreens', screenCases.lists, (c) =>
  expect(parseScreens(c.text)).toEqual(c.list ? { list: c.list } : { problem: c.problem }),
);
describe('parseCompare', () => {
  const read = (...screens: unknown[]) => parseCompare(JSON.stringify({ screens }));

  it('reads pictures and differences, by file name only and inside the picture', () => {
    const picture = { state: 'filled', theme: 'dark', file: '../../built/memory.filled.dark.png' } as const;
    const difference = { state: 'filled', x: 120, y: 7.5, text: 'The filter is too close' } as const;
    expect(read({ id: 'memory', pictures: [picture], differences: [difference] })).toEqual({
      comparison: {
        screens: [
          {
            id: 'memory',
            pictures: [{ ...picture, file: 'memory.filled.dark.png' }],
            differences: [{ ...difference, x: 100 }],
          },
        ],
      },
    });
  });
});
