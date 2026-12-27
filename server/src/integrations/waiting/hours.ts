import path from 'node:path';
import { changeQuiet, readQuiet, takeQuiet } from '../../../../shared/node/quiet.js';
import { readJsonSync, writeJsonSync } from '../../../../shared/node/json.js';
import type { Quiet } from '../../../../shared/quiet.js';
import { log } from '../../log.js';

const KEEP_MS = 30 * 24 * 3600_000;
const SETTLE_MS = 2_000;
const PHONE = 'phone';

// What another device was last heard to have: `at` of its hours.
type Device = { name: string; at: number; heard: number };

const listed = (names: string[]) =>
  names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`;

export const behindLine = (names: string[]) => {
  if (!names.length) return '';
  return names.length === 1
    ? `${names[0]} still has the old hours. It takes the new ones when it is back.`
    : `${listed(names)} still have the old hours. They take the new ones when they are back.`;
};

// The hours of the quiet nights, and which devices still have older ones. A Mac that has been off since this server
// started is still named, so what was heard is kept in a file.
export class Hours {
  private devices: Record<string, Device>;

  constructor(
    private dir: string,
    private phoneSeen: () => boolean,
    // The hours changed, here or on another device.
    private changed: () => void,
    private file?: string,
    // Sends hours that were chosen on this Mac to the phone.
    private toPhone?: (q: Quiet) => void,
  ) {
    const saved = readJsonSync<Record<string, Device> | null>(this.devicesFile, null);
    const recent = Object.entries(saved ?? {}).filter(([, d]) => d?.heard > Date.now() - KEEP_MS);
    this.devices = Object.fromEntries(recent);
  }

  private get devicesFile() {
    return path.join(this.dir, 'quiet-devices.json');
  }

  read = () => readQuiet(this.file);

  async change(hours: Omit<Quiet, 'at'>) {
    const chosen = await changeQuiet(hours, Date.now(), this.file);
    this.toPhone?.(chosen);
    this.changed();
  }

  async take(q: Quiet) {
    if (q.at <= this.read().at || !(await takeQuiet(q, this.file))) return false;
    this.changed();
    return true;
  }

  // Another Mac says who it is and which hours it has. phone: what it knows of the phone.
  heard(url: string, name: string, q: Quiet, phone?: number) {
    this.note(url, name, q.at);
    if (phone !== undefined) this.phoneHas(phone);
    void this.take(q).catch((err) => log('quiet', 'could not take the hours of another Mac', err));
  }

  // The phone connects to one Mac, which tells the others.
  phoneHas(at: number) {
    if (at <= (this.phoneAt() ?? -1)) return;
    this.note(PHONE, 'Your phone', at);
    this.changed();
  }

  phoneAt = (): number | undefined => this.devices[PHONE]?.at;

  private note(key: string, name: string, at: number) {
    const was = this.devices[key];
    const now = Date.now();
    if (was && was.at === at && was.name === name && now - was.heard < 3600_000) return;
    this.devices[key] = { name, at, heard: now };
    try {
      writeJsonSync(this.devicesFile, this.devices);
    } catch (err) {
      log('quiet', 'could not save which hours a device has', err);
    }
  }

  behind() {
    const { at } = this.read();
    const late = Object.entries(this.devices).filter(
      ([key, d]) => key !== PHONE && d.at < at && d.heard > Date.now() - KEEP_MS,
    );
    const phone = this.phoneSeen() && (this.phoneAt() ?? 0) < at;
    return [...new Set([...(phone ? ['Your phone'] : []), ...late.map(([, d]) => d.name)])];
  }

  // A device that is there takes a change within a moment, so it is not named meanwhile.
  async settled() {
    for (const until = Date.now() + SETTLE_MS; this.behind().length && Date.now() < until; ) await Bun.sleep(50);
  }
}
