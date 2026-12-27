import type { Account, AccountName, OnAccount } from '../../../../shared/protocol.js';
import { answeredWith } from '../../../../shared/account.js';
import { accountLabels, profileOf } from '../../settings.js';
import { isAskFolder } from '../../workspace/files.js';
import type { AccountUse, AskAccounts, Blocked } from '../types.js';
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

// Mordin goes on with the other account by himself, and only from the start of a question. A chat never moves by itself.
export function mordinOn(cwd: string) {
  if (!isAskFolder(cwd)) return null;
  const own = homeAccount(cwd);
  const why = blockedOn(own);
  const account = why && goesOnWith(own);
  return account ? { account, note: answeredWith(profileOf(cwd), why) } : null;
}

// Both full: the earliest reset, as either can take the question. An account that is signed out has no time to wait for.
function askBlocked(cwd: string): Blocked | null {
  const why = blockedOn(homeAccount(cwd));
  if (!why || mordinOn(cwd)) return null;
  const until = Math.min(...(['main', 'alt'] as const).filter(full).map(limitedUntil));
  return why.why === 'full' ? { ...why, until } : why;
}

export const askAccounts = (cwd: string, hasRoom: (a: Account) => Promise<boolean>): AskAccounts | null =>
  isAskFolder(cwd)
    ? {
        blocked: () => askBlocked(cwd),
        async withRoom() {
          const own = homeAccount(cwd);
          if (!blockedOn(own) && (await hasRoom(own))) return { account: own };
          const other = mordinOn(cwd);
          return other && (await hasRoom(other.account)) ? other : null;
        },
      }
    : null;

// A question to Mordin on the other account reads only what Mekk has stored, or its answer could have mail of that one.
export const storedOnly = (cwd: string, a: Account) => isAskFolder(cwd) && a !== homeAccount(cwd);

const full = (a: Account) => blockedOn(a)?.why === 'full';

export function accountUse(used: Account, cwd: string): AccountUse {
  const own = homeAccount(cwd);
  const other = goesOnWith(used);
  const bothFull = isAskFolder(cwd) && full('main') && full('alt');
  return {
    own: named(own),
    used: named(used),
    ...(other && { other: named(other) }),
    ...(bothFull && { bothFull }),
    room: !blockedOn(own),
  };
}

// The sign-in a chat uses, for the process that does not run it.
export const signInOf = (c: { sessionId: string | null; cwd: string }) =>
  `claude:${(c.sessionId && savedAccounts()[c.sessionId]) || homeAccount(c.cwd)}`;

// For a chat that has not started in the folder yet.
export function onAccountIn(cwd: string): OnAccount {
  const mordin = mordinOn(cwd);
  const { room: _, ...use } = accountUse(mordin?.account ?? homeAccount(cwd), cwd);
  if (mordin) return { ...use, told: true };
  const blocked = isAskFolder(cwd) ? askBlocked(cwd) : blockedOn(use.own.id);
  const waits = blocked && { why: blocked.why, ...(blocked.until && { until: blocked.until }) };
  return { ...use, ...(waits && { waits }) };
}

// The name of the account a build or a saved chat runs on, undefined when it is the folder's own. The file is read, for the
// process that does not run the chat.
export function elsewhere({ account, session }: { account?: Account; session?: string | null }, cwd: string) {
  const a = account ?? (session ? savedAccounts()[session] : undefined);
  return a && a !== homeAccount(cwd) ? accountLabels()[a] : undefined;
}
