import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const FIFO = path.join(os.homedir(), '.mekk/notify.fifo');

// One line to the menu bar app (app/menubar/Notice.swift). id: a place, where a new notification replaces the one before
// and `remove` takes it away. clear: takes all of Mekk's notifications away. silent: no sound and no banner, only in the Notification Centre. pops: with a
// banner after all. buttons: what stands under it; a press goes to POST /api/waiting/answer with `row` and `request`.
export type BannerLine =
  | {
      title: string;
      subtitle: string;
      body: string;
      url: string;
      id?: string;
      silent?: true;
      pops?: true;
      row?: string;
      request?: string;
      buttons?: { id: string; label: string; reply?: true; open?: true }[];
    }
  | { remove: string }
  | { clear: true };

// A macOS notification from the menu bar app, so it has Mekk's icon and a click opens the url in Mekk. False when the
// app does not run or has not opened its pipe yet: a push to the phone still goes out.
export function sendBanner(line: BannerLine): boolean {
  if (process.platform !== 'darwin') return false;
  try {
    const fd = fs.openSync(FIFO, fs.constants.O_WRONLY | fs.constants.O_NONBLOCK);
    try {
      fs.writeSync(fd, `${JSON.stringify(line)}\n`);
    } finally {
      fs.closeSync(fd);
    }
    return true;
  } catch {
    return false;
  }
}

export const banner = (title: string, subtitle: string, body: string, url: string) =>
  void sendBanner({ title, subtitle, body, url });
