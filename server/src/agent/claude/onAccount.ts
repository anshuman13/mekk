import type { Account, AccountName, OnAccount } from '../../../../shared/protocol.js';
import { accountLabels } from '../../settings.js';
import type { AccountUse, Blocked } from '../types.js';
import { accountUsed, homeAccount, limitedUntil, loggedIn, otherAccount, savedAccounts } from './accounts.js';
import { signInState } from './signIn.js';

// Why an account can't take a message now, by its sign-in and its mark.
export function blockedOn(a: Account): Blocked | null {
  if (signInState(a) !== 'in') return { why: 'signed_out', until: null };
  const until = limitedUntil(a);
  return until > Date.now() ? { why: 'full', until } : null;
}

// Without a Work account there is nothing to tell apart, so the one there is has the name of the provider.
const single = () => !loggedIn('alt') && !accountUsed('alt');

const named = (id: Account): AccountName => ({ id, name: single() ? 'Claude' : accountLabels()[id] });

// The account a chat can go on with, which is never one that is only picked by hand.
export function goesOnWith(a: Account): Account | null {
  const other = otherAccount(a);
  return other && !blockedOn(other) ? other : null;
}

export function accountUse(used: Account, cwd: string): AccountUse {
  const own = homeAccount(cwd);
  const other = goesOnWith(used);
  return { own: named(own), used: named(used), ...(other && { other: named(other) }), room: !blockedOn(own) };
}

// For a chat that has not started in the folder yet.
export function onAccountIn(cwd: string): OnAccount {
  const { room: _, ...use } = accountUse(homeAccount(cwd), cwd);
  const blocked = blockedOn(use.own.id);
  const waits = blocked && { why: blocked.why, ...(blocked.until && { until: blocked.until }) };
  return { ...use, ...(waits && { waits }) };
}

// The name of the account a build or a saved chat runs on, undefined when it is the folder's own. The file is read, for the
// process that does not run the chat.
export function elsewhere({ account, session }: { account?: Account; session?: string | null }, cwd: string) {
  const a = account ?? (session ? savedAccounts()[session] : undefined);
  return a && a !== homeAccount(cwd) ? accountLabels()[a] : undefined;
}
