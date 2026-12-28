import { expect, test, vi } from 'bun:test';
import * as assistant from '../integrations/assistant.js';
import { profileOf } from '../settings.js';
import { tasksBuilt, tasksStarted } from './builds.js';

test('a build leaves a canceled task canceled', async () => {
  const cwd = '/tmp/shop';
  const card = (id: string, board: string) => ({ id, profile: profileOf(cwd), status: 'card', board });
  const rows = vi.spyOn(assistant, 'hubRows').mockResolvedValue([card('a', 'dropped'), card('b', 'building')] as never);
  const push = vi.spyOn(assistant, 'hubPush').mockResolvedValue(undefined as never);
  const features = ['a', 'b'].map((id) => ({ id, card: id }));
  try {
    await tasksStarted(cwd, 'shop', features);
    await tasksBuilt(cwd, features);
    expect(push.mock.calls.map(([sent]) => sent.map((c) => [c.id, c.fields.board]))).toEqual([
      [['b', 'building']],
      [['b', 'done']],
    ]);
  } finally {
    rows.mockRestore();
    push.mockRestore();
  }
});
