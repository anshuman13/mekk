import type { Database } from 'bun:sqlite';
import { getMeta } from '../core/db.js';
import { readQuiet } from '../../../shared/node/quiet.js';
import { atNight, EVENING, lastMorning } from '../../../shared/quiet.js';
import { HOUR } from '../../../shared/time.js';
import { ymd } from '../../../shared/util.js';

// Whether the day's one notification has taken over what the night left. Until then nothing of the night goes out alone.

// How long after the night the message still comes, as when the hub was down.
const LASTS = 9 * HOUR;

// The last night, from the evening before until it ended, by the hours in Settings.
export const nightOf = (now: number) => lastMorning(readQuiet(), now);
export const isMorning = (now: number) => now < nightOf(now).to + LASTS;

export const briefId = (now: number) => `morning:${ymd(nightOf(now).to)}`;
export const madeKey = (now: number) => `brief:${ymd(nightOf(now).to)}`;
const made = (db: Database, now: number) => getMeta(db, madeKey(now)) != null;

// Mordin's reminders stay away from 17:00.
function isEvening(now: number) {
  const { to } = nightOf(now);
  const evening = new Date(to).setHours(EVENING, 0, 0, 0);
  return now >= (evening > to ? evening : to + LASTS);
}

// Whether an ask may be told alone. In the night none shows, so it waits for the morning.
export const morningTold = (db: Database, now = Date.now()) =>
  !atNight(readQuiet(), now) && (isEvening(now) || made(db, now));

// Until the message has come, or can no longer come.
export const remindersRest = (db: Database, now = Date.now()) => isEvening(now) || (isMorning(now) && !made(db, now));

// What waited for the morning to be told one by one (slack/hold.ts).
export const HELD = 'held:pushes';
export const SLACK_QUEUE = 'slack:unpushed';
export const MAIL_QUEUE = 'gmail:unpushed';
