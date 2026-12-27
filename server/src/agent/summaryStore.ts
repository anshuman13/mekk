import os from 'node:os';
import path from 'node:path';
import { jsonFile } from '../../../shared/node/json.js';
import { withoutKeys } from '../../../shared/util.js';

// One line on what a chat did, written until December 2026. Search still finds chats by them.
export type Summaries = Record<string, { text: string; at: number }>;

const store = jsonFile<Summaries>(path.join(os.homedir(), '.mekk', 'summaries.json'), {});

export const readSummaries = () => store.read();

export const forgetSummaries = (ids: string[]) => store.update((cur) => withoutKeys(cur, ids));
