import path from 'node:path';
import { readJsonSync, writeJsonSync } from '../../../../shared/node/json.js';
import { STATE_DIR } from '../../config.js';
import { log } from '../../log.js';
import type { WaitingRow } from './rows.js';

const KEPT = 500;

// Which requests have rung, so each rings once, also after a restart.
export class Rang {
  private ids: Set<string>;

  constructor(private file = path.join(STATE_DIR, 'rang.json')) {
    const saved = readJsonSync<unknown>(file, []);
    this.ids = new Set(Array.isArray(saved) ? saved.filter((id) => typeof id === 'string') : []);
  }

  // Whether a waiting chat makes a sound now.
  rings = (row: Pick<WaitingRow, 'asks'>) => row.asks.some((id) => !this.ids.has(id));

  note(rows: Pick<WaitingRow, 'asks'>[]) {
    const fresh = rows.flatMap((r) => r.asks).filter((id) => !this.ids.has(id));
    if (!fresh.length) return;
    this.ids = new Set([...this.ids, ...fresh].slice(-KEPT));
    try {
      writeJsonSync(this.file, [...this.ids]);
    } catch (err) {
      log('waiting', 'could not save what has rung', err);
    }
  }
}
