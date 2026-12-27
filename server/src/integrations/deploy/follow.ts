// Follows the deploys that were started in Mekk until they end, also after a restart, and tells how they ended.
import os from 'node:os';
import path from 'node:path';
import { jsonFile } from '../../../../shared/node/json.js';
import { log } from '../../log.js';
import { APP, post } from '../notify.js';
import { type End, type Telling, endWords } from './page.js';
import { endOf, statusesOf } from './steps.js';

const EVERY = 5000;
const HOUR = 60 * 60_000;
const KEEP_TOLD = 100;

export type Following = {
  id: number;
  repo: string;
  cwd: string;
  chat: string;
  // A chat gets another id when the chat host restarts, and keeps its session.
  session: string | null;
  app: string;
  env: string;
  told: Telling;
  at: number;
};
type Saved = { following: Following[]; told: number[] };

const file = jsonFile<Saved>(() => path.join(os.homedir(), '.mekk/deploys.json'), { following: [], told: [] });
let state: Saved = { following: [], told: [] };
let chatOf: (session: string) => string | undefined = () => undefined;

// Whether this server tells how the deploy ended, or did.
export const followed = (id: number) => state.told.includes(id) || state.following.some((f) => f.id === id);

// GitHub's list can lag behind a deploy that was just made.
export const newestFollowed = (repo: string, env: string) =>
  Math.max(0, ...state.following.filter((f) => f.repo === repo && f.env === env).map((f) => f.id));

const keep = async (change: (s: Saved) => Saved) => {
  state = change(state);
  await file.update(() => state).catch((err) => log('deploy', 'could not write what is followed', err));
};

function tell(f: Following, end: End) {
  const { title, body } = endWords(f.told, end);
  const chat = (f.session && chatOf(f.session)) || f.chat;
  const kind = end.how === 'failed' || end.how === 'silent' ? 'failed' : 'finished';
  // Without the session, so a muted chat does not silence it.
  post(
    title,
    f.app,
    body,
    { kind, target: { type: 'chat', id: chat }, page: 'deploy' },
    `${APP}/?chat=${chat}&page=deploy`,
  );
}

async function endOfDeploy(f: Following, every: number): Promise<End> {
  let failing = 0;
  for (;;) {
    const statuses = await statusesOf(f.cwd, f.repo, f.id).catch(() => null);
    const end = statuses && endOf(statuses, f.at);
    if (end) return end;
    failing = statuses ? 0 : failing || Date.now();
    if (failing && Date.now() - failing > HOUR) return { how: 'silent', step: '' };
    await new Promise((r) => setTimeout(r, every));
  }
}

async function run(f: Following, every: number) {
  tell(f, await endOfDeploy(f, every));
  await keep((s) => ({
    following: s.following.filter((o) => o.id !== f.id),
    told: [...s.told, f.id].slice(-KEEP_TOLD),
  }));
}

export async function follow(f: Following, every = EVERY) {
  if (followed(f.id)) return;
  await keep((s) => ({ ...s, following: [...s.following, f] }));
  void run(f, every);
}

export async function startFollowing(chatOfSession: typeof chatOf, every = EVERY) {
  chatOf = chatOfSession;
  const saved = await file.read();
  const known = new Set(state.following.map((f) => f.id));
  const old = saved.following.filter((f) => !known.has(f.id));
  state = { following: [...state.following, ...old], told: [...new Set([...saved.told, ...state.told])] };
  for (const f of old) void run(f, every);
}
