import { waitingLine } from '../../../../shared/chat/waitingLine.js';
import type { BannerLine } from '../../../../shared/node/banner.js';
import type { WaitingRow } from './rows.js';

export type PlaceId = 'waiting-first' | 'waiting-line';
type Place = { id: PlaceId; title: string; subtitle: string; body: string; url: string };

// At most two notifications: the chat that has waited longest, and one line for the others.
export function placesOf([first, ...others]: WaitingRow[], app: string): Place[] {
  if (!first) return [];
  const top: Place = {
    id: 'waiting-first',
    title: `${first.title}, on ${first.mac}`,
    subtitle: first.text,
    body: first.detail ?? '',
    url: `${app}/?chat=${first.chat}`,
  };
  const body = waitingLine(others.map((r) => r.title));
  return body ? [top, { id: 'waiting-line', title: 'Mekk', subtitle: '', body, url: `${app}/?view=chats` }] : [top];
}

const PLACES: PlaceId[] = ['waiting-first', 'waiting-line'];

// Shows the places through the menu bar app and sends only what changed. What it did not take goes again with `flush`.
export class Places {
  private shown = new Map<PlaceId, string>();
  private due = new Map<PlaceId, BannerLine>();

  constructor(
    private send: (line: BannerLine) => boolean,
    private app: string,
  ) {}

  // Only one place rings: the first when its own chat is new, else the line.
  show(rows: WaitingRow[], rings: (row: WaitingRow) => boolean) {
    const places = placesOf(rows, this.app);
    const loud = rows.some(rings) ? PLACES[rows[0] && rings(rows[0]) ? 0 : 1] : undefined;
    for (const id of PLACES) {
      const place = places.find((p) => p.id === id);
      const now = place ? JSON.stringify(place) : '';
      if (this.shown.get(id) === now && loud !== id) continue;
      this.shown.set(id, now);
      const before = this.due.get(id);
      const waitsToRing = before && !('remove' in before) && !before.silent;
      this.due.set(id, place ? { ...place, ...(loud !== id && !waitsToRing && { silent: true }) } : { remove: id });
    }
    return this.flush();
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
