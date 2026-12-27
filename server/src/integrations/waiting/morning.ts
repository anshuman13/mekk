import path from 'node:path';
import { z } from 'zod';
import { readJsonSync, writeJsonSync } from '../../../../shared/node/json.js';
import { atNight, lastMorning, type Quiet } from '../../../../shared/quiet.js';
import { ymd } from '../../../../shared/util.js';
import { log } from '../../log.js';
import type { WaitingRow } from './rows.js';

// The message of a morning, which every Mac shows once. opened: on one of your devices, so it goes from the others.
export const saidShape = z.object({
  title: z.string().max(500),
  text: z.string().max(2000),
  at: z.number(),
  opened: z.literal(true).optional(),
});
export type Said = z.output<typeof saidShape>;

// How long Mordin has for his message before the chats of the night show by themselves. A Mac that slept through the
// morning counts from when it woke, so only the time between two looks counts, and never much of it.
const WAIT_MS = 5 * 60_000;
const LOOK_MS = 10_000;
// More than one phone or Mac can miss.
const HELD_MAX = 1000;

const saved = z.object({
  said: saidShape.optional(),
  // The `at` of the message this Mac has shown.
  shown: z.number().default(0),
  // You swiped it away here.
  swiped: z.boolean().default(false),
  // What waited in the night that ends at `night`.
  night: z.number().default(0),
  held: z.array(z.string()).default([]),
});

export const morningId = (said: Pick<Said, 'at'>) => `morning:${ymd(said.at)}`;

type Look = { now: number; quiet: Quiet; rows: WaitingRow[] };
// rows: what the places may show. silent: what of it makes no sound. show: the message, when it comes up now.
type Shows = { rows: WaitingRow[]; silent: WaitingRow[]; show?: Said; remove: boolean };

// What waited in the night stays out of the two places while the message of the morning stands for it.
export class Morning {
  private s: z.output<typeof saved>;
  private file: string;
  private waited = 0;
  private looked = 0;

  constructor(dir: string) {
    this.file = path.join(dir, 'morning.json');
    const was = saved.safeParse(readJsonSync<unknown>(this.file, {}));
    this.s = was.success ? was.data : saved.parse({});
  }

  get said() {
    return this.s.said;
  }

  private save(change: Partial<z.output<typeof saved>>) {
    this.s = { ...this.s, ...change };
    try {
      writeJsonSync(this.file, this.s);
    } catch (err) {
      log('waiting', 'could not save the message of the morning', err);
    }
  }

  // From Mordin, or from another Mac that has it. True when it is news.
  take(said: Said) {
    const was = this.s.said;
    if (was && said.at < was.at) return false;
    if (was?.at === said.at && (was.opened || !said.opened)) return false;
    this.save({ said, ...(was?.at !== said.at && { swiped: false }) });
    return true;
  }

  open() {
    const { said } = this.s;
    return said && !said.opened && this.take({ ...said, opened: true }) ? said : undefined;
  }

  swipe() {
    if (this.s.said) this.save({ swiped: true });
  }

  private isHeld = (r: WaitingRow) => r.asks.every((a) => this.s.held.includes(a));

  look({ now, quiet, rows }: Look): Shows {
    const passed = Math.min(Math.max(now - this.looked, 0), LOOK_MS);
    this.looked = now;
    if (atNight(quiet, now)) {
      this.keep(rows, quiet, now);
      return { rows, silent: [], remove: false };
    }
    const { said, shown } = this.s;
    const today = said && said.at >= lastMorning(quiet, now).to && ymd(said.at) === ymd(now) ? said : undefined;
    const stands = today && !today.opened ? today : undefined;
    this.waited = stands ? 0 : this.waited + passed;
    return {
      ...this.free(rows, quiet, today),
      show: stands && shown !== stands.at ? stands : undefined,
      remove: Boolean(said?.opened && shown === said.at),
    };
  }

  // What of the night may show, now that it is over.
  private free(rows: WaitingRow[], quiet: Quiet, today?: Said): Pick<Shows, 'rows' | 'silent'> {
    if (!this.s.held.length) return { rows, silent: [] };
    const held = rows.filter(this.isHeld);
    const silent = today && (today.opened || (this.s.swiped && held.length < rows.length));
    if (!silent && (today || (quiet.on && this.waited < WAIT_MS)))
      return { rows: rows.filter((r) => !held.includes(r)), silent: [] };
    this.save({ held: [] });
    return { rows, silent: silent ? held : [] };
  }

  private keep(rows: WaitingRow[], quiet: Quiet, now: number) {
    this.waited = 0;
    const night = lastMorning(quiet, now).to;
    const old = this.s.night === night ? this.s.held : [];
    const held = [...new Set([...old, ...rows.flatMap((r) => r.asks)])].slice(-HELD_MAX);
    if (this.s.night !== night || held.length !== old.length) this.save({ night, held });
  }

  // The menu bar app has the message, or took it away.
  wasShown(said: Said) {
    this.save({ shown: said.at });
  }

  wasRemoved() {
    this.save({ shown: 0 });
  }
}
