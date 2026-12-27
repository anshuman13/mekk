import { describe, expect, it } from 'bun:test';
import { readFindings, readScreens } from './recap.js';
import { withFixes } from '../fixes.js';
import { addTasks, finalCheck } from '../../../../../shared/build/specTasks.js';

const spec = `Goal: x
Final check: \`bun run check\`

## Tasks
- [x] One
- [x] Two
- [~] Three (needs a key)
`;
describe('finalCheck', () => {
  it('reads the command, skip, or nothing', () => {
    expect(finalCheck(spec)).toEqual({ command: 'bun run check' });
    expect(finalCheck('**Final check:** `make test`.')).toEqual({ command: 'make test' });
    expect(finalCheck('Final check: skip')).toEqual({ skip: true });
    expect(finalCheck('Final check: run all tests')).toEqual({});
    expect(finalCheck('```\nFinal check: `rm x`\n```\n- [ ] Final check, review')).toEqual({});
  });
});

it('new tasks go after the last one and its notes', () => {
  expect(addTasks('## Tasks\n- [x] One\n  a note\n\n## Later\ntext', ['Fix'])).toBe(
    '## Tasks\n- [x] One\n  a note\n- [ ] Fix\n\n## Later\ntext',
  );
});

it('reads findings once each, and none from prose', () => {
  const lines = 'Finding (serious): a.ts:1 loses the text\n- **Finding (minor)**: b.ts:2 slow';
  expect(readFindings(['No serious finding yet.', lines, lines])).toEqual([
    { text: 'a.ts:1 loses the text', serious: true },
    { text: 'b.ts:2 slow', serious: false },
  ]);
});

it('reads the screens the diff changes', () => {
  const lines =
    'Finding (minor): b.ts:2 slow\nScreen (new): Archive.\n- **Screen (layout)**: `Usage`\nNo Screen (new) else';
  expect(readScreens(['On it.', lines])).toEqual([
    { name: 'Archive', change: 'new' },
    { name: 'Usage', change: 'layout' },
  ]);
});

it('makes at most 3 tasks, the failed command first', () => {
  const four = ['a', 'b', 'c', 'd'].map((text) => ({ text, serious: true }));
  const { check, tasks } = withFixes('failed', four, 'bun test');
  expect(tasks).toEqual([
    'Fix from the final check: `bun test` fails',
    'Fix from the final check: a',
    'Fix from the final check: b',
  ]);
  expect(check.fixes).toBe(3);
  expect(check.findings.filter((f) => !f.task).map((f) => f.text)).toEqual(['c', 'd']);
});
