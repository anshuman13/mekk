import type { Why } from '../../../shared/account.js';
import type { Account } from '../../../shared/protocol.js';
import {
  assertSubscriptionEnv,
  limitedUntil,
  signedIn,
  type verifyLimit,
} from '../../../server/src/agent/claude/accounts.js';
import { ACCOUNT_OF } from '../calendar/calendar.js';
import type { Profile } from '../core/db.js';

type Verify = typeof verifyLimit;

// A failure whose text the phone shows as it is.
export class Failure extends Error {
  constructor(
    message: string,
    readonly until: number | null = null,
  ) {
    super(message);
  }
}

export class SignedOut extends Failure {
  constructor(profile: Profile) {
    super(`The ${profile} Claude account is not signed in on Mordin's Mac.`);
  }
}

// No account has room before `until`, so the work waits for it.
export class NoRoom extends Failure {}

// away: why the profile's own account did not take it. Only what Mekk has stored is read then, since the mail and
// calendar connected to the other account are not of this profile.
export type Seat = { account: Account; away: Why | null };

const OTHER: Record<Profile, Profile> = { work: 'personal', personal: 'work' };

function checkEnv() {
  try {
    assertSubscriptionEnv();
  } catch {
    throw new Failure("Mordin's Mac has API credentials set, so nothing was asked. Remove them first.");
  }
}

const fullNow = (account: Account): Why | null => {
  const until = limitedUntil(account);
  return until > Date.now() ? { why: 'full', until } : null;
};

async function blockedOn(account: Account, verify: Verify): Promise<Why | null> {
  if (!signedIn(account)) return { why: 'signed_out', until: null };
  return (await verify(account)) ? fullNow(account) : null;
}

export function atLimit(profile: Profile) {
  const full = fullNow(ACCOUNT_OF[profile]);
  return full && new Failure(`The ${profile} Claude account is at its usage limit.`, full.until);
}

// For what only the profile's own account can do.
export async function checkAccount(profile: Profile, verify: Verify) {
  checkEnv();
  const blocked = await blockedOn(ACCOUNT_OF[profile], verify);
  if (blocked) throw blocked.why === 'signed_out' ? new SignedOut(profile) : atLimit(profile);
}

// The profile's own account, else the one of the other profile. refused: what a run found out about an account.
export async function accountFor(profile: Profile, verify: Verify, refused = new Map<Account, Why>()): Promise<Seat> {
  checkEnv();
  const look = async (p: Profile) => refused.get(ACCOUNT_OF[p]) ?? (await blockedOn(ACCOUNT_OF[p], verify));
  const own = await look(profile);
  if (!own) return { account: ACCOUNT_OF[profile], away: null };
  const other = await look(OTHER[profile]);
  if (!other) return { account: ACCOUNT_OF[OTHER[profile]], away: own };
  const resets = [own.until, other.until].filter((t) => t !== null);
  if (!resets.length) throw new SignedOut(profile);
  const full = own.until === null ? OTHER[profile] : profile;
  throw new NoRoom(
    resets.length === 2
      ? 'Both Claude accounts are at their usage limit.'
      : `The ${full} Claude account is at its usage limit.`,
    Math.min(...resets),
  );
}

function refusal(err: unknown, account: Account): Why | null {
  if (err instanceof SignedOut) return { why: 'signed_out', until: null };
  return err instanceof Failure ? null : fullNow(account);
}

// Does work on an account that has room. When that one runs out on the way, it begins again on the other, once.
export async function withRoom<T>(profile: Profile, verify: Verify, work: (seat: Seat) => Promise<T>): Promise<T> {
  const refused = new Map<Account, Why>();
  for (;;) {
    const seat = await accountFor(profile, verify, refused);
    try {
      return await work(seat);
    } catch (err) {
      const why = refusal(err, seat.account);
      if (!why || refused.has(seat.account)) throw err;
      refused.set(seat.account, why);
    }
  }
}
