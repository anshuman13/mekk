import { expect, test } from 'bun:test';
import { appendFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { STATE_DIR } from '../../config.js';
import { openChat, transcripts } from './saved.js';

test('a half last line loses only that line', () => {
  const chat = openChat('/shop');
  chat.say('first');
  appendFileSync(path.join(STATE_DIR, `openrouter-private/chats/${chat.id}.jsonl`), '{"message":{"role":"us');
  openChat('/shop', chat.id).say('second');
  expect(openChat('/shop', chat.id).messages.map((m) => m.text)).toEqual(['first', 'second']);
});

test('a chat from an older version says so, and can be deleted', async () => {
  const { id } = openChat('/shop');
  await transcripts.remove(id);
  const info = { sessionId: id, cwd: '/shop', title: 'Old' };
  writeFileSync(
    path.join(STATE_DIR, `openrouter-private/chats/${id}.json`),
    JSON.stringify({ info, events: [], messages: [] }),
  );
  expect(await transcripts.info(id)).toMatchObject({ title: 'Old' });
  expect(() => openChat('/shop', id)).toThrow('older version of Mekk');
  await transcripts.remove(id);
  expect(transcripts.path(id)).toBeNull();
});
