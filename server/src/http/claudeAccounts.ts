import type { ClaudeAccount, SetupRow, SignIn } from '../../../shared/workspace/setup.js';
import type { ProviderLogin, Who } from '../agent/types.js';

type Slot = ProviderLogin & { account: NonNullable<ProviderLogin['account']> };

// ChatGPT has one account, which is never the same as a Claude one.
const slots = (logins: ProviderLogin[]) => logins.filter((l): l is Slot => !!l.account && l.id.startsWith('claude:'));

// One email can belong to several organisations, each with its own plan and limits, so both must match.
const isSame = (a: Who | null, b: Who | null) =>
  !!a?.signedIn &&
  !!b?.signedIn &&
  !!a.email &&
  a.email.toLowerCase() === b.email?.toLowerCase() &&
  (a.orgId ?? a.org) === (b.orgId ?? b.org);

const twins = (all: Slot[], one: Slot) => all.filter((o) => o !== one && isSame(o.account.who, one.account.who));

const list = (names: string[]) =>
  names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`;
const named = (all: Slot[]) => list(all.map((s) => s.account.slot));

export type Room = {
  fullUntil: (id: string) => number | null;
  left: (id: string) => ClaudeAccount['left'];
  waiting: (id: string) => ClaudeAccount['waiting'];
};

const asAccount = ({ id, state, account }: Slot, room?: Room): ClaudeAccount => {
  const { slot, who } = account;
  const fullUntil = state === 'in' ? room?.fullUntil(id) : null;
  const left = state === 'in' ? room?.left(id) : undefined;
  const waiting = state === 'in' ? [] : (room?.waiting(id) ?? []);
  return {
    id,
    slot,
    state,
    ...(who?.email && { email: who.email }),
    ...(who?.org && { org: who.org }),
    ...(fullUntil && { fullUntil }),
    ...(left && { left }),
    ...(waiting.length && { waiting }),
  };
};

export function claudeAccounts(logins: ProviderLogin[], room?: Room): ClaudeAccount[] {
  const all = slots(logins);
  return all.map((s) => {
    const same = twins(all, s);
    return { ...asAccount(s, room), ...(same.length && { same: `Same account as ${named(same)}` }) };
  });
}

export function codexAccount(login: ProviderLogin, room?: Room) {
  if (!login.account) return undefined;
  return { ...asAccount(login as Slot, room), ...(login.install && { install: true }) };
}

// Who a finished sign-in took. The browser gives the account it has open, so another one than before is said.
export function signedInAs(logins: ProviderLogin[], id: string, before?: string): Partial<SignIn> {
  const login = logins.find((l) => l.id === id);
  const email = login?.account?.who?.email;
  if (!login || !email) return {};
  const all = slots(logins);
  const same = all.includes(login as Slot) ? twins(all, login as Slot) : [];
  const other = !!before && before.toLowerCase() !== email.toLowerCase();
  const warns = same.length
    ? `${named(same)} is signed in to this account already`
    : other && `This is another account than ${before}`;
  return { email, ...(warns && { warns }) };
}

// The setup row for slots that hold one account. Home shows it, so it names the slots and not the email.
export function sameAccountRow(logins: ProviderLogin[]): SetupRow | null {
  const all = slots(logins);
  const same = all.filter((s) => twins(all, s).length);
  if (!same.length) return null;
  return {
    id: 'same-account',
    state: 'failing',
    text: `${named(same)} are signed in to the same Claude account`,
    action: { label: 'Show accounts', kind: 'page', value: 'models' },
  };
}
