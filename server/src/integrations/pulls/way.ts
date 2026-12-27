// How each project is merged, as picked last.
import os from 'node:os';
import path from 'node:path';
import { jsonFile } from '../../../../shared/node/json.js';
import type { MergeWay } from '../../../../shared/protocol.js';

// biome-ignore lint/style/noProcessEnv: tests keep their choices in a folder of their own
const DIR = process.env.AGENTVIEW_PULLS_DIR ?? path.join(os.homedir(), '.mekk');
const WAYS: MergeWay[] = ['squash', 'merge', 'rebase'];
const store = jsonFile<Record<string, MergeWay>>(path.join(DIR, 'merge-ways.json'), {});

export const isWay = (m: unknown): m is MergeWay => WAYS.includes(m as MergeWay);

export const wayOf = async (repo: string): Promise<MergeWay> => (await store.read())[repo] ?? 'squash';

export async function keepWay(repo: string, way: unknown) {
  if (!isWay(way)) throw new Error('method must be squash, merge or rebase');
  await store.update((all) => ({ ...all, [repo]: way }));
}
