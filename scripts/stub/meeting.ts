// The meeting Rollout review, which ended today, in each state of its page, and what a look for its recording does.
// POST /stub/meeting with one of MEETING_STATES. Look again, another kind and Use my notes take a step of /stub/pace.
import type { Change } from '../../assistant/src/core/sync';
import { meetingRow, putRows } from './hub';
import {
  ADA,
  ALAN,
  BARBARA,
  type Fields,
  GRACE,
  type HubRow,
  TRANSCRIPTS,
  at,
  meeting,
  task,
  workday,
} from './hubRows';
import { paceMs } from './prompt';

const TITLE = 'Rollout review';
const ID = 'cal:review';
const MIN = 60_000;

const SUMMARY =
  'The first twelve shops get the vans on 25 January, a week after the training. Alan sends the budget before Friday.';
const DECIDED = [
  'Start with twelve shops',
  'Train them on 18 January',
  'Paper receipts stay for a month',
  'Barbara answers the shops until March',
  'No van leaves without a phone in it',
  'Look at the numbers again on 1 February',
];
const NOTES = 'Start with twelve shops\nTrain them on 18 January';

type Held = Fields & { status?: string };
const FIRST: [string, Held][] = [
  ['Invite the first twelve shops', { at: workday(1, '09:00') }],
  ['Find a trainer for the vans', {}],
  ['Send the plan to Ada', { at: at(0, '16:00') }],
];
const MORE: [string, Held][] = [
  ['Ask the print shop for labels that hold in the rain, and for a price for all twelve shops', {}],
  ['Book the room for the training on 18 January', { at: workday(5, '09:00') }],
  ['Write the page about the vans for the shops', {}],
  ['Ask Barbara who opens on Sundays', {}],
  ['Count the crates in the store', { at: workday(3, '09:00') }],
  ['Send Grace the list of phone numbers', {}],
  ['Compare the two offers for winter tyres', {}],
  ['Order twelve chargers', {}],
  ['Plan the first week of February', { at: at(20, '09:00') }],
  ['Tell the shops which day their van comes', { status: 'unassigned' }],
  ['Write down who has a key', { status: 'unassigned' }],
  ['Find a place to park in the north', { status: 'unassigned' }],
];

type State = { tasks: [string, Held][]; meeting: Fields; look: 'found' | 'nothing' | { why: string } };
const read: Fields = { transcript: 'done', summary: SUMMARY, decisions: JSON.stringify(DECIDED) };
const unread: Fields = { transcript: 'waiting', summary: null, decisions: null, others: null, links: null, room: null };
const full = { why: 'Work is full until 14:00' };
const out = { why: 'Work is signed out' };

export const MEETING_STATES: Record<string, State> = {
  filled: { tasks: FIRST, meeting: read, look: 'found' },
  fifteen: { tasks: [...FIRST, ...MORE], meeting: read, look: 'found' },
  handled: { tasks: FIRST.map(([t, f]) => [t, { ...f, status: 'open' }]), meeting: read, look: 'found' },
  room: { tasks: FIRST, meeting: { ...read, room: 'Room Fjord' }, look: 'found' },
  looking: { tasks: [], meeting: unread, look: 'nothing' },
  missing: { tasks: [], meeting: { ...unread, transcript: 'missing' }, look: 'nothing' },
  failed: { tasks: [], meeting: { ...unread, transcript: 'failed', ...out }, look: out },
  full: { tasks: [], meeting: { ...unread, ...full }, look: full },
};

let state = MEETING_STATES.filled;

// Half past ten today, or an hour ago before that is over.
const began = () => Math.min(at(0, '10:30'), Math.floor((Date.now() - 60 * MIN) / (5 * MIN)) * 5 * MIN);

const itemId = (n: number) => `review-${n}`;
const item = (n: number, title: string, fields: Fields): HubRow => {
  const r = task(itemId(n), title, { source: 'action', status: 'suggested', meeting_id: ID, people: TITLE, ...fields });
  return stamped(r);
};
// Every value newer than what an app wrote before.
function stamped(r: HubRow): HubRow {
  const now = Date.now();
  return { ...r, updated_at: now, field_times: Object.fromEntries(Object.keys(r.fields).map((f) => [f, now])) };
}
const gone = (id: string): Change => ({
  table: 'items',
  id,
  profile: 'work',
  updated_at: Date.now(),
  deleted: true,
  fields: {},
});
const live = (r: HubRow): Change => ({ ...r, deleted: false });

// Two other meetings with tasks to approve, besides the platform sync of hubRows.ts, which has one.
const numbers = (): HubRow[] => [
  stamped(
    meeting('numbers-2', 'Monthly numbers', workday(-3, '15:00'), 60, {
      people: [ADA, BARBARA, 'Donald Knuth'],
      transcript: 'done',
      summary: 'Sales per week go up. The report gets one page.',
    }),
  ),
  item(40, 'Cut the report to one page', { meeting_id: 'cal:numbers-2', people: 'Monthly numbers' }),
];

function rows({ tasks, meeting: fields }: State): Change[] {
  const held = meeting('review', TITLE, began(), 30, { people: [ADA, ALAN, GRACE], transcript: 'done', notes: NOTES });
  const others = JSON.stringify([
    { who: ALAN, what: 'Send the budget before Friday' },
    { who: GRACE, what: 'Write the training page' },
  ]);
  const links = JSON.stringify([{ title: 'Rollout plan', url: 'https://docs.example.com/rollout-plan' }]);
  const review = { ...held, fields: { ...held.fields, others, links, ...fields } };
  const made = tasks.map(([title, f], n) => item(n, title, f));
  const summed = fields.transcript === 'done';
  const more = summed
    ? [
        item(30, SUMMARY.split('. ')[0], { status: 'note', text: `${SUMMARY.split('. ')[0]}.` }),
        item(31, 'Order lunch for the training', { status: 'dismissed' }),
        ...numbers(),
      ]
    : [];
  const kept = new Set([...made, ...more].map((r) => r.id));
  const old = [...Array(42).keys()].map(itemId).filter((id) => !kept.has(id));
  return [live(stamped(review)), ...[...made, ...more].map(live), ...old.map(gone)];
}

export function setMeeting(name: string) {
  const next = Object.hasOwn(MEETING_STATES, name) ? MEETING_STATES[name] : undefined;
  if (!next) return false;
  state = next;
  putRows(rows(next));
  return true;
}

// 90 minutes with "vans" in ten lines.
const TALK = [
  'The list of shops is in the plan.',
  'I can take that one.',
  'Do we know who opens on Sundays?',
  'Barbara has the numbers from last week.',
  'Then let us write it down.',
  'That works for me.',
  'We looked at this in December too.',
];
const VANS = ['When do the vans come?', 'The vans come on 25 January.', 'Then the training is a week before the vans.'];
TRANSCRIPTS[`work:${ID}`] = Array.from({ length: 600 }, (_, i) => {
  const who = [ADA, ALAN, GRACE][i % 3];
  return `${who}: ${i % 60 === 17 ? VANS[Math.floor(i / 60) % VANS.length] : TALK[i % TALK.length]}`;
}).join('\n');

type Asked = { id?: string; format?: string; notes?: boolean };
type Reply = { body: unknown; status?: number };
const stops = new Map<string, () => void>();

function save(id: string, asked: Asked) {
  const old = meetingRow(id);
  const mine = asked.notes || old?.transcript === 'notes';
  const text = mine ? `From your notes: ${old?.notes ?? ''}` : (old?.summary ?? SUMMARY);
  const said = asked.format ? `${text.replace(/ Written as .*$/, '')} Written as ${asked.format}.` : text;
  const fields: Fields = {
    summary: said,
    why: null,
    transcript: mine ? 'notes' : 'done',
    ...(asked.format && { format: asked.format }),
  };
  putRows([{ table: 'meetings', id, profile: 'work', updated_at: Date.now(), fields }]);
  return { body: { saved: 1 } };
}

async function look(asked: Asked): Promise<Reply> {
  const id = asked.id ?? '';
  const stopped = await new Promise<boolean>((done) => {
    stops.set(id, () => done(true));
    setTimeout(() => done(false), paceMs());
  });
  stops.delete(id);
  if (stopped) return { body: { saved: 0, stopped: true } };
  if (asked.notes || asked.format || state.look === 'found') return save(id, asked);
  if (state.look === 'nothing') return { body: { saved: 0 } };
  return { body: { error: state.look.why, why: state.look.why }, status: 502 };
}

export async function meetingWrite(method: string, path: string, body: string): Promise<Reply | null> {
  if (method !== 'POST') return null;
  if (path === '/api/assistant/transcripts') return look(JSON.parse(body) as Asked);
  if (path !== '/api/assistant/transcripts/stop') return null;
  const stop = stops.get((JSON.parse(body) as Asked).id ?? '');
  stop?.();
  return { body: { stopped: stop ? 1 : 0 } };
}
