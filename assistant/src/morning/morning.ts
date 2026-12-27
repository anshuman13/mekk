import type { Database } from 'bun:sqlite';
import { pushNtfy } from '../../../shared/node/ntfy.js';
import { view } from '../../../shared/node/pushPayload.js';
import type { MorningChats } from '../../../shared/hub/types.js';
import { DAY, dayStart, MIN } from '../../../shared/time.js';
import { numberWord } from '../../../shared/util.js';
import { getMeta, type Profile, pruneMeta, setMeta } from '../core/db.js';
import { loop } from '../core/once.js';
import { applyChanges } from '../core/sync.js';
import { inWeekHours } from '../core/time.js';
import { reviewTask } from '../jobs/remind.js';
import { dropNight } from '../slack/hold.js';
import { readJson } from '../thread/card.js';
import { type Pick, pick, summedUp } from './pick.js';
import { briefId, isMorning, madeKey, nightOf } from './told.js';

const KEEP = 60 * DAY;
// biome-ignore lint/style/noProcessEnv: the server on this Mac, read per call; tests pass their own
const server = () => process.env.AGENTVIEW_URL ?? 'http://127.0.0.1:7777';

type Words = { title: string; text: string };
// What is still to be sent, kept until the phone's push went out and the Macs have it.
type Unsent = Words & { onMacs?: boolean; onPhone?: boolean };
const wordsKey = (now: number) => `brieftext:${briefId(now)}`;

const GROUPS: Record<string, string> = {
  chat: 'chats that wait',
  failed: 'chats that failed',
  built: 'builds that are done',
};
const NAMED = 2;

// The rest in a few words: several chats or builds of one kind are one thing.
function restOf([first, ...more]: Pick[]) {
  const kind = (p: Pick) => p.key.split(':')[0];
  const said = new Set<string>();
  return more.flatMap((p) => {
    const group = GROUPS[kind(p)];
    const same = more.filter((x) => kind(x) === kind(p)).length;
    if (!group || same < 2) return [p.next];
    if (said.has(group)) return [];
    said.add(group);
    return [`${numberWord(same).toLowerCase()} ${kind(first) === kind(p) ? 'more ' : ''}${group}`];
  });
}

// The one notification: what waits first, and the rest in one sentence. Null when nothing waits.
export function words(picked: Pick[]): Words | null {
  const [first] = picked;
  if (!first) return null;
  const rest = restOf(picked);
  if (!rest.length) return { title: first.lead, text: first.why };
  const text = rest.length > NAMED ? `${rest.slice(0, NAMED).join(', ')}, and more` : rest.join(', and ');
  return { title: first.lead, text: `Then ${text.replace(/[.]$/, '')}.` };
}

// Null when the server does not answer.
async function readChats(now: number): Promise<MorningChats | null> {
  const res = await fetch(`${server()}/api/morning?since=${nightOf(now).from}`, {
    signal: AbortSignal.timeout(10_000),
  }).catch(() => null);
  return res?.ok ? ((await res.json().catch(() => null)) as MorningChats | null) : null;
}

function prune(db: Database, now: number) {
  pruneMeta(db, 'brief:', now - 2 * DAY);
  const old = db
    .prepare("SELECT id, profile FROM briefs WHERE deleted = 0 AND kind IN ('morning', 'slack') AND to_at < ?")
    .all(now - KEEP) as { id: string; profile: Profile }[];
  applyChanges(
    db,
    old.map((b) => ({
      table: 'briefs',
      id: b.id,
      profile: b.profile,
      deleted: true,
      updated_at: now,
      fields: { text: null, rows: null },
    })),
  );
}

// A quiet day has its brief too, with no rows. The chats are in each profile's row, so either one alone has them.
function save(db: Database, profiles: Profile[], picked: Pick[], text: string, now: number) {
  const rows = (profile: Profile) =>
    picked
      .filter((p) => p.profile === profile || p.section === 'chats')
      .map(({ profile: _, lead: __, next: ___, ...entry }) => entry);
  applyChanges(
    db,
    profiles.map((profile) => ({
      table: 'briefs',
      id: briefId(now),
      profile,
      updated_at: now,
      fields: { kind: 'morning', text, rows: JSON.stringify(rows(profile)), from_at: dayStart(now), to_at: now },
    })),
  );
}

// mac: the server on this Mac takes it and shows it on every Mac. False when it did not answer.
export type Tell = { push: typeof pushNtfy; mac: (said: Words) => Promise<boolean> };
const tellMe: Tell = {
  push: pushNtfy,
  mac: ({ title, text }) =>
    fetch(`${server()}/api/morning/say`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ title, text }),
      signal: AbortSignal.timeout(10_000),
    }).then(
      (r) => r.ok,
      () => false,
    ),
};

// A server that restarts is asked again this long. The chats show by themselves 5 minutes after the night.
const WAIT = 3 * MIN;
const NO_CHATS: MorningChats = { chats: [], failed: [], built: [] };

// Makes the day's brief and what its notification says. False while the server does not answer.
async function make(db: Database, now: number, chats: typeof readChats) {
  const news = await chats(now);
  if (!news && now < nightOf(now).to + WAIT) return false;
  prune(db, now);
  const profiles: Profile[] = inWeekHours(now, 0, 24) ? ['work', 'personal'] : ['personal'];
  const picked = pick(db, profiles, news ?? NO_CHATS, now);
  for (const m of profiles.flatMap((p) => summedUp(db, p, now))) reviewTask(db, m, now);
  const said = words(picked);
  save(db, profiles, picked, said?.title ?? 'Nothing waits for you', now);
  setMeta(db, madeKey(now), String(now));
  dropNight(db, now);
  if (said) setMeta(db, wordsKey(now), JSON.stringify(said));
  return true;
}

// When the night ends the day gets one brief and one notification, for all that waits and all that happened in the
// night. The weekend leaves out work. When the hub was down it comes later that day.
export async function morning(db: Database, now = Date.now(), tell = tellMe, chats = readChats) {
  if (!isMorning(now)) return null;
  if (!getMeta(db, madeKey(now)) && !(await make(db, now, chats))) return null;
  const unsent = readJson<Unsent>(getMeta(db, wordsKey(now)) ?? null) as Unsent | null;
  if (!unsent) return null;
  const { title, text } = unsent;
  const extra = { kind: 'needs' as const, morning: true as const, target: view('go') };
  const onMacs = unsent.onMacs || (await tell.mac({ title, text }).catch(() => false));
  const onPhone = unsent.onPhone || (await tell.push(title, '', text, '', '', extra).catch(() => false));
  if (!onMacs || !onPhone) {
    setMeta(db, wordsKey(now), JSON.stringify({ title, text, onMacs, onPhone }));
    return null;
  }
  db.prepare("DELETE FROM meta WHERE key LIKE 'brieftext:%'").run();
  return { title, text };
}

export function startMorning(db: () => Database, every = 60_000) {
  loop('brief', every, () => morning(db()));
}
