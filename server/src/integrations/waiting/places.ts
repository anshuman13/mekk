import { waitingLine } from '../../../../shared/chat/waitingLine.js';
import type { BannerLine } from '../../../../shared/node/banner.js';
import type { Kept, Note } from './answers.js';
import type { Button } from './asks.js';
import { keyOf, type WaitingRow } from './rows.js';

export type PlaceId = 'waiting-first' | 'waiting-line';
type Place = Extract<BannerLine, { title: string }> & { id: PlaceId };

// What there is to show: the chats that wait, the longest wait first, the answers that wait for a Mac, and what stays
// for a minute after a press. up: whether the Mac of a chat answers.
export type Waited = { rows: WaitingRow[]; kept: Kept[]; note?: Note; up: (row: WaitingRow) => boolean };

const KEPT_BUTTONS: Button[] = [
  { id: 'retry', label: 'Retry' },
  { id: 'back', label: 'Take it back' },
];

const clock = (at: number) => new Date(at).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
const SAID: Record<string, string> = { allow: 'Allow', deny: 'Deny', stop: 'Nothing, just stop' };

function keptPlace({ row, button, said, tried }: Kept): Pick<Note, 'text' | 'detail' | 'buttons'> {
  const what = `“${SAID[button] ?? said}”`;
  const buttons = KEPT_BUTTONS;
  return tried
    ? {
        text: `${row.mac} does not answer yet`,
        detail: `Tried at ${clock(tried)}. ${what} goes out by itself when it is back.`,
        buttons,
      }
    : {
        text: 'Your answer has not arrived',
        detail: `${row.mac} is asleep or offline. ${what} is kept and goes out when it is back.`,
        buttons,
      };
}

// A Mac that answers goes before an answer that is kept.
function firstOf({ rows, kept, note, up }: Waited) {
  if (note) return { row: note.row, shows: note, request: note.row.id };
  const row = kept.length ? rows.find(up) : rows[0];
  if (row) return { row, shows: row, request: row.id };
  const [k] = kept;
  return k && { row: k.row, shows: keptPlace(k), request: k.key, kept: k };
}

// At most two notifications: the chat that has waited longest, and one line for the others.
export function placesOf(w: Waited, app: string): Place[] {
  const first = firstOf(w);
  if (!first) return [];
  const { row, shows, request } = first;
  const top: Place = {
    id: 'waiting-first',
    title: `${row.title}, on ${row.mac}`,
    subtitle: shows.text,
    body: shows.detail ?? '',
    url: `${row.from ?? app}/?chat=${row.chat}`,
    row: keyOf(row),
    request,
    buttons: shows.buttons,
  };
  const body = waitingLine(
    w.rows.filter((r) => r !== row).map((r) => r.title),
    w.kept.filter((k) => k !== first.kept).map((k) => ({ title: k.row.title, mac: k.row.mac })),
  );
  return body ? [top, { id: 'waiting-line', title: 'Mekk', subtitle: '', body, url: `${app}/?view=chats` }] : [top];
}

const PLACES: PlaceId[] = ['waiting-first', 'waiting-line'];

// Shows the places through the menu bar app and sends only what changed. What it did not take goes again with `flush`.
export class Places {
  private shown = new Map<PlaceId, string>();
  private due = new Map<PlaceId, Place | { remove: string }>();

  constructor(
    private send: (line: BannerLine) => boolean,
    private app: string,
  ) {}

  // Only one place rings: the first when its own chat is new, else the line. pop: after an answer in the notification
  // the first place comes up again, without a sound.
  show(w: Waited, rings: (row: WaitingRow) => boolean, pop = false) {
    const places = placesOf(w, this.app);
    const first = w.rows.find((r) => r.id === places[0]?.request);
    const loud = w.rows.some(rings) ? PLACES[first && rings(first) ? 0 : 1] : undefined;
    for (const id of PLACES) {
      const place = places.find((p) => p.id === id);
      const now = place ? JSON.stringify(place) : '';
      if (this.shown.get(id) === now && loud !== id) continue;
      this.shown.set(id, now);
      this.due.set(id, place ? { ...place, ...this.sound(id, loud === id, pop) } : { remove: id });
    }
    return this.flush();
  }

  private sound(id: PlaceId, loud: boolean, pop: boolean): Pick<Place, 'silent' | 'pops'> {
    const before = this.due.get(id);
    const waitsToRing = before && !('remove' in before) && !before.silent;
    if (loud || waitsToRing) return {};
    return { silent: true, ...(pop && id === PLACES[0] && { pops: true }) };
  }

  // macOS takes a notification away when you press it. What still waits then is shown again.
  pressed = (id: PlaceId) => this.shown.delete(id);

  // Everything was taken away. What still shows goes again, without a sound.
  cleared() {
    this.shown.clear();
    this.due.clear();
  }

  // False while the menu bar app does not listen.
  flush() {
    for (const [id, line] of this.due) {
      if (!this.send(line)) return false;
      this.due.delete(id);
    }
    return true;
  }
}
