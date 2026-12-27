import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { expect, it, vi } from 'bun:test';
import { clock } from '../../../shared/util.js';
import { markLimited } from './claude/accounts.js';
import { quickAnswer } from './quickAnswer.js';

it('asks nobody about a work folder while Work is full', async () => {
  const alt = process.env.AGENTVIEW_ALT_CLAUDE ?? '';
  mkdirSync(alt, { recursive: true });
  writeFileSync(path.join(alt, '.claude.json'), JSON.stringify({ oauthAccount: {} }));
  const until = Date.now() + 60_000;
  markLimited('alt', until);
  const haiku = vi.fn(async () => 'answer');
  const verifyLimit = async (a: string) => a === 'alt';
  await expect(quickAnswer('Name this', '/work/app', 1000, { haiku, verifyLimit })).rejects.toThrow(
    `Account 2 is full until`,
  );
  await expect(quickAnswer('Name this', '/work/app', 1000, { haiku, verifyLimit })).rejects.toThrow(clock(until));
  expect(haiku).not.toHaveBeenCalled();
});
