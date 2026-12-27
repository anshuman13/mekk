// Work trips and their receipts, kept by the server in ~/.mekk/travel. Android mirrors the logic in TravelLogic.kt.

export const CATEGORIES = ['Flight', 'Train', 'Taxi', 'Hotel', 'Meal', 'Other'] as const;
export type Category = (typeof CATEGORIES)[number];

export const PLAN_KINDS = ['flight', 'train', 'taxi', 'hotel', 'meal', 'event', 'other'] as const;
export type PlanKind = (typeof PLAN_KINDS)[number];
export const KIND_ICONS: Record<PlanKind, string> = {
  flight: 'send',
  train: 'arrow-right',
  taxi: 'location',
  hotel: 'home',
  event: 'calendar',
  meal: 'coffee',
  other: 'circle-filled',
};

// day is YYYY-MM-DD; start and end are HH:MM wall-clock times, or '' (an end needs a start).
export type PlanItem = {
  id: string;
  day: string;
  start: string;
  end: string;
  kind: PlanKind;
  title: string;
  place: string;
  ref: string;
};

export type CheckItem = { id: string; text: string; done: boolean };

// calendar: found in the calendar and kept up to date from it. own: what the user named or dated, which the calendar no
// longer changes; edited says the same of both in trips from before it. seen: what the calendar said last, so a change by
// hand is told from one in the calendar. A missing plan reads as [].
export type Trip = {
  id: string;
  name: string;
  from: string;
  to: string;
  notes: string;
  plan?: PlanItem[];
  checklist?: CheckItem[];
  createdAt: number;
  calendar?: boolean;
  edited?: boolean;
  own?: { name: boolean; days: boolean };
  seen?: { name: string; from: string; to: string; plan: PlanItem[] };
};

// read: pending while Claude reads the file, done or failed after, skipped for a file it cannot read (not an image or PDF).
export type Receipt = {
  id: string;
  tripId: string;
  file: string;
  name: string;
  mime: string;
  merchant: string;
  amount: number | null;
  currency: string;
  date: string;
  category: Category;
  note: string;
  read: 'pending' | 'done' | 'failed' | 'skipped';
  addedAt: number;
};

export type ReceiptFields = Partial<Pick<Receipt, 'merchant' | 'amount' | 'currency' | 'date' | 'category'>>;
// dismissed: names and dates of calendar trips the user deleted, so they are not found again. home: the user's start address for trip briefs.
export type TravelData = {
  trips: Trip[];
  receipts: Receipt[];
  dismissed?: { from: string; to: string; name?: string }[];
  home?: string;
};

export const RECEIPT_PROMPT = [
  'This is a receipt or invoice from a work trip. Answer with one JSON object and nothing else:',
  '{"merchant": "<shop, airline, hotel or company>", "amount": <total paid as a number>, "currency": "<ISO code such as NOK or EUR>", "date": "<YYYY-MM-DD of the purchase>", "category": "<one of Flight, Train, Taxi, Hotel, Meal, Other>"}',
  'Use null for anything you cannot read.',
].join('\n');

const MIMES: Record<string, string> = {
  jpg: 'image/jpeg',
  jpeg: 'image/jpeg',
  png: 'image/png',
  gif: 'image/gif',
  webp: 'image/webp',
  heic: 'image/heic',
  pdf: 'application/pdf',
};

export const mimeOf = (name: string) => MIMES[name.split('.').pop()?.toLowerCase() ?? ''] ?? 'application/octet-stream';

export function parseReceipt(text: string): ReceiptFields {
  const m = text.match(/\{[\s\S]*\}/);
  if (!m) return {};
  let raw: Record<string, unknown>;
  try {
    raw = JSON.parse(m[0]);
  } catch {
    return {};
  }
  const out: ReceiptFields = {};
  if (typeof raw.merchant === 'string' && raw.merchant.trim()) out.merchant = raw.merchant.trim().slice(0, 80);
  const amount = typeof raw.amount === 'string' ? Number(raw.amount.replace(',', '.')) : raw.amount;
  if (typeof amount === 'number' && Number.isFinite(amount)) out.amount = Math.round(amount * 100) / 100;
  if (typeof raw.currency === 'string' && /^[A-Za-z]{3}$/.test(raw.currency.trim()))
    out.currency = raw.currency.trim().toUpperCase();
  if (typeof raw.date === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(raw.date)) out.date = raw.date;
  const cat = CATEGORIES.find((c) => c.toLowerCase() === String(raw.category ?? '').toLowerCase());
  if (cat) out.category = cat;
  return out;
}

export function totals(receipts: Receipt[]) {
  const by = new Map<string, number>();
  for (const r of receipts)
    if (r.amount != null) by.set(r.currency || '?', (by.get(r.currency || '?') ?? 0) + r.amount);
  return [...by]
    .map(([currency, sum]) => ({ currency, sum: Math.round(sum * 100) / 100 }))
    .sort((a, b) => b.sum - a.sum);
}

export const totalsText = (receipts: Receipt[]) =>
  totals(receipts)
    .map((t) => `${amountText(t.sum)} ${t.currency}`)
    .join(' + ');

export const formatAmount = (n: number) => n.toFixed(2).replace(/\.00$/, '');

// "12 480,50", as Finance writes it.
export const amountText = (n: number) =>
  formatAmount(n)
    .replace('.', ',')
    .replace(/\B(?=(\d{3})+(?!\d))(?<!,\d*)/g, '\u00a0');

const cell = (v: string) => (/[",\n]/.test(v) ? `"${v.replace(/"/g, '""')}"` : v);

export function receiptsCsv(receipts: Receipt[]) {
  const rows = [...receipts].sort((a, b) => (a.date || '9').localeCompare(b.date || '9') || a.addedAt - b.addedAt);
  const lines = rows.map((r) =>
    [r.date, r.merchant, r.category, r.amount == null ? '' : formatAmount(r.amount), r.currency, r.note, r.name]
      .map(cell)
      .join(','),
  );
  return `${['Date,Merchant,Category,Amount,Currency,Note,File', ...lines].join('\n')}\n`;
}

export type TripState = '' | 'now' | 'upcoming' | 'past';

export const tripState = (t: Pick<Trip, 'from' | 'to'>, today: string): TripState =>
  !t.from ? '' : t.from <= today && today <= (t.to || t.from) ? 'now' : t.from > today ? 'upcoming' : 'past';

const dayNumber = (d: string) => Date.UTC(+d.slice(0, 4), +d.slice(5, 7) - 1, +d.slice(8, 10)) / 86_400_000;
const addDay = (d: string) => new Date((dayNumber(d) + 1) * 86_400_000).toISOString().slice(0, 10);

export function tripStateText(t: Pick<Trip, 'from' | 'to'>, today: string) {
  const state = tripState(t, today);
  if (state !== 'upcoming') return { '': '', now: 'Now', past: 'Past' }[state];
  const n = dayNumber(t.from) - dayNumber(today);
  return n === 1 ? 'In 1 day' : `In ${n} days`;
}

export type TripFacts = { state: TripState; stateText: string; totals: string; receipts: number };

export function tripFacts(t: Pick<Trip, 'from' | 'to'>, receipts: Receipt[], today: string): TripFacts {
  return {
    state: tripState(t, today),
    stateText: tripStateText(t, today),
    totals: totalsText(receipts),
    receipts: receipts.length,
  };
}

export function sortTrips(trips: Trip[], today: string) {
  const rank = (t: Trip) => ['now', 'upcoming', 'past', ''].indexOf(tripState(t, today));
  return [...trips].sort(
    (a, b) =>
      rank(a) - rank(b) ||
      (rank(a) === 2
        ? (b.to || b.from).localeCompare(a.to || a.from)
        : rank(a) === 3
          ? 0
          : a.from.localeCompare(b.from)),
  );
}

export function splitTrips(trips: Trip[], today: string) {
  const sorted = sortTrips(trips, today);
  return {
    active: sorted.filter((t) => tripState(t, today) !== 'past'),
    archived: sorted.filter((t) => tripState(t, today) === 'past'),
  };
}

const isDay = (v: unknown): v is string => typeof v === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(v);
const isTime = (v: unknown): v is string => typeof v === 'string' && /^([01]\d|2[0-3]):[0-5]\d$/.test(v);
const clip = (v: unknown, max: number) => (typeof v === 'string' ? v.trim().slice(0, max) : '');

const byTime = (a: PlanItem, b: PlanItem) => a.day.localeCompare(b.day) || a.start.localeCompare(b.start);

export function cleanPlan(raw: unknown, newId: () => string): PlanItem[] {
  if (!Array.isArray(raw)) return [];
  const seen = new Set<string>();
  const items = raw.flatMap((r): PlanItem[] => {
    const title = clip(r?.title, 120);
    if (!title || !isDay(r.day)) return [];
    const start = isTime(r.start) ? r.start : '';
    const kind = PLAN_KINDS.find((k) => k === clip(r.kind, 20).toLowerCase()) ?? 'other';
    let id = clip(r.id, 40);
    if (!id || seen.has(id)) id = newId();
    seen.add(id);
    return [
      {
        id,
        day: r.day,
        start,
        end: start && isTime(r.end) ? r.end : '',
        kind,
        title,
        place: clip(r.place, 80),
        ref: clip(r.ref, 80),
      },
    ];
  });
  return items.sort(byTime).slice(0, 200);
}

// Whether two plans hold the same items, ignoring ids.
export const samePlan = (a: PlanItem[], b: PlanItem[]) =>
  a.length === b.length &&
  a.every((x, i) => (['day', 'start', 'end', 'kind', 'title', 'place', 'ref'] as const).every((k) => x[k] === b[i][k]));

export function groupPlan(plan: PlanItem[]) {
  const days: { day: string; items: PlanItem[] }[] = [];
  for (const item of [...plan].sort(byTime)) {
    const last = days[days.length - 1];
    if (last?.day === item.day) last.items.push(item);
    else days.push({ day: item.day, items: [item] });
  }
  return days;
}

export function nextItem(plan: PlanItem[], now: string) {
  return [...plan]
    .sort(byTime)
    .find((i) => i.start && `${i.end && i.end < i.start ? addDay(i.day) : i.day} ${i.end || i.start}` > now);
}

export function fileTrip(trips: Trip[], date: string, today: string) {
  const dated = sortTrips(trips, today).filter((t) => t.from);
  if (!dated.length) return trips[0];
  const d = date || today;
  const gap = (t: Trip) => Math.max(dayNumber(t.from) - dayNumber(d), dayNumber(d) - dayNumber(t.to || t.from), 0);
  const nearest = dated.reduce((best, t) =>
    gap(t) < gap(best) || (gap(t) === gap(best) && t.from < best.from) ? t : best,
  );
  return dated.find((t) => gap(t) === 0) ?? dated.find((t) => tripState(t, today) === 'now') ?? nearest;
}

export type FoundTrip = Pick<Trip, 'name' | 'from' | 'to'> & { plan: PlanItem[] };

export const TRIPS_PROMPT = [
  'These are calendar events, one per line: start | end | title | location. Dates and times are local.',
  'Find the trips, for work or leisure: days the user spends away from their home city, shown by flights, trains, hotel stays or events in another city. Leave out events at home and plans to book travel.',
  'Answer with a JSON array and nothing else, one object per trip:',
  '{"name": "<destination and what the trip is for, such as Stockholm training or Paris holiday>", "from": "<YYYY-MM-DD of departure>", "to": "<YYYY-MM-DD of return>", "plan": [{"d": "<YYYY-MM-DD>", "s": "<HH:MM start or empty>", "e": "<HH:MM end or empty>", "k": "<flight, train, taxi, hotel, meal, event or other>", "t": "<title, such as the route or the event>", "p": "<place>", "r": "<flight number or booking code>"}]}',
  'The plan lists each flight or train, the hotel stay, and the events on the trip in time order, at most 40 items. Take d, s and e from the event lines as they are written, so you guess no year or time zone. No notes.',
  'Answer [] when there are no trips.',
].join('\n');

export function parseTrips(text: string, newId: () => string): FoundTrip[] {
  const m = text.match(/\[[\s\S]*\]/);
  if (!m) return [];
  let raw: unknown;
  try {
    raw = JSON.parse(m[0]);
  } catch {
    return [];
  }
  if (!Array.isArray(raw)) return [];
  return raw.flatMap((t) => {
    const name = clip(t?.name, 120);
    if (!name || !isDay(t.from)) return [];
    const to = isDay(t.to) && t.to >= t.from ? t.to : t.from;
    const plan = Array.isArray(t.plan)
      ? t.plan.map((p: Record<string, unknown> | null) => ({
          day: p?.d,
          start: p?.s,
          end: p?.e,
          kind: p?.k,
          title: p?.t,
          place: p?.p,
          ref: p?.r,
        }))
      : [];
    return [{ name, from: t.from, to, plan: cleanPlan(plan, newId) }];
  });
}

const overlaps = (a: { from: string; to: string }, b: { from: string; to: string }) =>
  !!a.from && a.from <= (b.to || b.from) && b.from <= (a.to || a.from);

// Words of a trip's name that say nothing about where it goes.
const COMMON = new Set(
  'trip,travel,holiday,vacation,visit,weekend,week,day,days,the,and,for,with,from,until,til,med,tur,ferie,helg'.split(
    ',',
  ),
);
const nameWords = (name: string) =>
  name
    .toLowerCase()
    .split(/[^\p{L}]+/u)
    .filter((w) => w.length > 2 && !COMMON.has(w) && !WORK_WORDS.includes(w));

const low = (v: string) => v.trim().toLowerCase();
// Every trip starts at the same station, so only where one stays or goes to something counts.
const placesOf = (plan: PlanItem[]) =>
  plan.filter((i) => ['hotel', 'event', 'meal'].includes(i.kind) && i.place).map((i) => low(i.place));
const refsOf = (plan: PlanItem[]) => plan.filter((i) => i.ref).map((i) => low(i.ref));
const share = (a: string[], b: string[]) => a.some((x) => b.includes(x));

// The same trip: days in common, and the same destination, booking code or place.
function sameTrip(t: Trip, f: FoundTrip) {
  const [mine, theirs] = [[...(t.plan ?? []), ...(t.seen?.plan ?? [])], f.plan];
  const days = overlaps(t, f) || (!!t.seen && overlaps(t.seen, f));
  const names = nameWords(`${t.name} ${t.seen?.name ?? ''}`);
  return (
    days &&
    (share(names, nameWords(f.name)) || share(refsOf(mine), refsOf(theirs)) || share(placesOf(mine), placesOf(theirs)))
  );
}

const sameItem = (a: PlanItem, b: PlanItem) => samePlan([a], [b]);

// The item of `from` that is this one, also after it was moved: by its code, else by its title, the same day first.
function itemLike(i: PlanItem, from: PlanItem[]) {
  const same = from.filter(
    (x) => x.kind === i.kind && (i.ref && x.ref ? low(x.ref) === low(i.ref) : low(x.title) === low(i.title)),
  );
  return same.find((x) => x.day === i.day) ?? same[0];
}

// The plan with what changed in the calendar since `seen`. What the user added, changed or took out stays that way.
function followPlan(mine: PlanItem[], seen: PlanItem[], found: PlanItem[]) {
  const left = [...seen];
  const plan = new Map(mine.map((i) => [i.id, i]));
  const now: PlanItem[] = [];
  for (const f of found) {
    const was = itemLike(f, left);
    if (was) left.splice(left.indexOf(was), 1);
    const id = was?.id ?? f.id;
    now.push({ ...f, id });
    const own = plan.get(id);
    if (was ? own && sameItem(own, was) : !itemLike(f, mine)) plan.set(id, { ...f, id });
  }
  for (const gone of left) {
    const own = plan.get(gone.id);
    if (own && sameItem(own, gone)) plan.delete(gone.id);
  }
  return { plan: [...plan.values()].sort(byTime), seen: now };
}

function follow(t: Trip, f: FoundTrip): Trip {
  const own = t.own ?? { name: !!t.edited, days: !!t.edited };
  const next = {
    ...t,
    ...(!own.name && { name: f.name }),
    ...(!own.days && { from: f.from, to: f.to }),
  };
  const mine = t.plan ?? [];
  // Nobody knows what was changed by hand in a trip that was edited before Mekk kept what the calendar said.
  const unsure = !t.seen && !!t.edited;
  const base = t.seen?.plan ?? mine;
  const followed = f.plan.length && !unsure ? followPlan(mine, base, f.plan) : null;
  const seen = { name: f.name, from: f.from, to: f.to, plan: followed?.seen ?? (unsure ? f.plan : base) };
  return { ...next, ...(followed && !samePlan(followed.plan, mine) && { plan: followed.plan }), seen };
}

const changed = (a: Trip, b: Trip) => a.name !== b.name || a.from !== b.from || a.to !== b.to || a.plan !== b.plan;

export function mergeTrips(
  d: TravelData,
  found: FoundTrip[],
  newId: () => string,
  now: number,
  today: string,
): TravelData & { added: number; updated: number } {
  let trips = d.trips;
  let added = 0;
  let updated = 0;
  const met = new Set<string>();
  const wasDeleted = (f: FoundTrip) =>
    (d.dismissed ?? []).some((x) => overlaps(x, f) && (!x.name || share(nameWords(x.name), nameWords(f.name))));
  for (const f of found) {
    if ((f.to || f.from) < today) continue;
    const same = trips.filter((t) => sameTrip(t, f));
    const match = same.find((t) => !met.has(t.id));
    if (match) {
      met.add(match.id);
      const fills = !match.calendar && f.plan.length > 0 && !match.plan?.length;
      const next = match.calendar ? follow(match, f) : fills ? { ...match, plan: f.plan } : match;
      if (changed(match, next)) updated++;
      trips = trips.map((t) => (t === match ? next : t));
    } else if (!same.length && !wasDeleted(f)) {
      const id = newId();
      met.add(id);
      trips = [...trips, { id, createdAt: now, calendar: true, notes: '', ...f, seen: { ...f } }];
      added++;
    }
  }
  return { ...d, trips, added, updated };
}

export function cleanChecklist(raw: unknown, newId: () => string): CheckItem[] {
  if (!Array.isArray(raw)) return [];
  const seen = new Set<string>();
  return raw
    .flatMap((r): CheckItem[] => {
      const text = clip(typeof r?.text === 'string' ? r.text.replace(/\s*[\r\n]+\s*/g, ' ') : '', 200);
      if (!text) return [];
      const id = typeof r.id === 'string' && r.id && !seen.has(r.id) ? r.id : newId();
      seen.add(id);
      return [{ id, text, done: r.done === true }];
    })
    .slice(0, 100);
}

export type TripFields = {
  name?: string;
  from?: string;
  to?: string;
  notes?: string;
  plan?: unknown;
  checklist?: unknown;
};

// A field that is not sent stays as it is.
export function applyTripSave(old: Trip, fields: TripFields, newId: () => string): Trip {
  const plan = fields.plan === undefined ? old.plan : cleanPlan(fields.plan, newId);
  const checklist = fields.checklist === undefined ? old.checklist : cleanChecklist(fields.checklist, newId);
  const next = {
    ...old,
    name: fields.name ?? old.name,
    from: fields.from ?? old.from,
    to: fields.to ?? old.to,
    notes: fields.notes ?? old.notes,
    ...(plan && { plan }),
    ...(checklist && { checklist }),
  };
  if (!old.calendar) return next;
  // Only a new name or new days stop the calendar, and only for those.
  const was = old.own ?? { name: !!old.edited, days: !!old.edited };
  const own = {
    name: was.name || next.name !== old.name,
    days: was.days || next.from !== old.from || next.to !== old.to,
  };
  return own.name || own.days ? { ...next, own } : next;
}

export const WORK_WORDS = [
  'conference',
  'meeting',
  'offsite',
  'workshop',
  'training',
  'summit',
  'talk',
  'keynote',
  'customer',
  'client',
];

export function tripKind(trip: Trip): 'work' | 'leisure' {
  const titles = [trip.name, ...(trip.plan ?? []).filter((i) => i.kind === 'event').map((i) => i.title)];
  return titles.some((t) =>
    t
      .toLowerCase()
      .split(/[^\p{L}]+/u)
      .some((w) => WORK_WORDS.includes(w)),
  )
    ? 'work'
    : 'leisure';
}

// Receipts are for a work trip, and for any trip that has one.
export const wantsReceipts = (trip: Trip, receipts: number) => receipts > 0 || tripKind(trip) === 'work';

// The other trips under way while this one is.
export const alsoNow = (trips: Trip[], trip: Trip, today: string) =>
  tripState(trip, today) === 'now' ? trips.filter((t) => t.id !== trip.id && tripState(t, today) === 'now') : [];

export const tripRange = (t: Pick<Trip, 'from' | 'to'>) =>
  !t.from ? 'no dates' : !t.to || t.to === t.from ? t.from : `${t.from} to ${t.to}`;

export function tripText(trip: Trip, receipts: Receipt[]) {
  const lines = [`Trip ${trip.id}: ${trip.name}, ${tripRange(trip)}`];
  const plan = trip.plan ?? [];
  if (plan.length) {
    lines.push('Itinerary:');
    for (const g of groupPlan(plan)) {
      lines.push(g.day);
      for (const i of g.items)
        lines.push(
          `- ${i.start ? `${i.start}${i.end ? `-${i.end}` : ''} ` : ''}${i.kind}: ${[i.title, i.place, i.ref].filter(Boolean).join(' · ')} [${i.id}]`,
        );
    }
  }
  const checklist = trip.checklist ?? [];
  if (checklist.length)
    lines.push('Checklist:', ...checklist.map((c) => `- [${c.done ? 'x' : ' '}] ${c.text} [${c.id}]`));
  if (receipts.length) {
    const sorted = [...receipts].sort((a, b) => (a.date || '9').localeCompare(b.date || '9'));
    lines.push(
      `Receipts (${totalsText(receipts) || 'no amounts'}):`,
      ...sorted.map(
        (r) =>
          `- ${r.date || 'no date'} ${r.merchant || r.name} ${r.amount == null ? 'no amount' : `${amountText(r.amount)} ${r.currency}`}`,
      ),
    );
  }
  if (trip.notes) lines.push('Notes:', trip.notes);
  return lines.join('\n');
}

export function tripAsk(trip: Trip, receipts: Receipt[], home: string) {
  return [
    'Give me a short, practical brief for this trip. Check with your calendar, files and web tools rather than guess, and keep it tight.',
    '1. Getting there: for each outbound flight or train, when to leave home to reach the airport or station, with public transport and taxi options, travel times and buffer for check-in and security; then from the arrival airport or station to the hotel; then the trip back home.',
    '2. Readiness: for work events and talks, ask whether the deck or material is ready and offer to find it in my files, Drive or the calendar event and help finish it. Check-in reminders, passport and boarding passes, a hotel booked for every night, gaps in the plan.',
    '3. A short packing and weather note for the destination and dates.',
    '4. A checklist of open items at the end.',
    'When I tell you something worth keeping (a time to leave, a booking code, a taxi booked, the deck is done), note it on the trip at once with mcp__mekk__travel, and add or tick checklist items as things get done. The trip page shows them.',
    'Offer to set a wake-up or leave-home alarm on my phone with mcp__mekk__phone_alarm.',
    `This looks like a ${tripKind(trip)} trip.`,
    home
      ? `Home: ${home}`
      : 'My start address is unknown: ask me for it and save it with mcp__mekk__travel (action home).',
    '',
    tripText(trip, receipts),
  ].join('\n');
}
