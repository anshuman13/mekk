import { clock } from './util.js';

const DAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];
const MONTHS = [
  'January',
  'February',
  'March',
  'April',
  'May',
  'June',
  'July',
  'August',
  'September',
  'October',
  'November',
  'December',
];
// Whole days from one time to another. Noon, so an hour more or less in a day does not count.
const daysTo = (from: Date, to: Date) =>
  Math.round((to.setHours(12, 0, 0, 0) - from.setHours(12, 0, 0, 0)) / 86_400_000);

// The day of a reset: nothing today, the weekday within six days, the date after that.
export function dayOf(at: number, now = Date.now()) {
  const days = daysTo(new Date(now), new Date(at));
  const d = new Date(at);
  if (days <= 0) return '';
  return days <= 6 ? DAYS[d.getDay()] : `${d.getDate()} ${MONTHS[d.getMonth()]}`;
}

// "12:10", "Monday 09:00" or "4 January 09:00".
export const untilTime = (at: number, now = Date.now()) => [dayOf(at, now), clock(at)].filter(Boolean).join(' ');

const NAMES = { work: 'Work', personal: 'Personal' };
const MISSING = {
  work: 'Slack, mail, the work calendar and Linear are missing.',
  personal: 'Mail and the personal calendar are missing.',
};

export type Why = { why: 'full' | 'signed_out'; until: number | null };

// Under an answer Mordin gave with the account of the other profile, without what is connected to either.
export function answeredWith(own: keyof typeof NAMES, { why, until }: Why, now = Date.now()) {
  const state = why === 'signed_out' ? 'signed out' : until ? `full until ${untilTime(until, now)}` : 'full';
  const used = NAMES[own === 'work' ? 'personal' : 'work'];
  return `Answered with ${used}, because ${NAMES[own]} is ${state}. ${MISSING[own]}`;
}
