import { untilTime } from '../../../shared/account.js';
import { accountLabels } from '../settings.js';
import { homeAccount, limitedUntil, verifyLimit } from './claude/accounts.js';
import { haiku } from './claude/haiku.js';

const deps = { verifyLimit, haiku };

// A one-turn Haiku answer on the own account of `cwd`, never on the other one: the text belongs to a chat or its changes.
export async function quickAnswer(prompt: string, cwd: string, timeout = 30_000, d = deps) {
  const account = homeAccount(cwd);
  if (await d.verifyLimit(account))
    throw new Error(`${accountLabels()[account]} is full until ${untilTime(limitedUntil(account))}`);
  return d.haiku(prompt, account, timeout);
}
