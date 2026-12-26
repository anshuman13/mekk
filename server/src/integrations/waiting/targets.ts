import type { Answered } from '../../../../shared/chat/answeredBy.js';
import type { BuildAct, BuildView, ClientMessage, PendingRequest } from '../../../../shared/protocol.js';
import type { Host } from '../../host/client.js';

const TIMEOUT_MS = 15_000;

// Where an answer goes: the Mac that asked.
export type Target = {
  pending: (chat: string) => Promise<PendingRequest[]>;
  send: (chat: string, msg: ClientMessage) => Promise<unknown>;
  build: (chat: string, run: string) => Promise<BuildView | null>;
  act: (chat: string, run: string, act: BuildAct) => Promise<unknown>;
  answered: (id: string) => Promise<Answered | null>;
};

// The Mac does not answer, so the same can be sent again later.
export class Away extends Error {}

export const thisMac = (host: Pick<Host, 'req'>): Target => ({
  pending: async (chat) =>
    (await host.req<{ pending: PendingRequest[] }>({ op: 'state', id: chat, limit: 0 })).pending ?? [],
  send: (chat, msg) => host.req({ op: 'cmd', id: chat, msg, on: 'Mac' }),
  build: (chat, run) => host.req({ op: 'build', id: chat, run, ask: 'view' }),
  act: (chat, run, act) => host.req({ op: 'build', id: chat, run, ask: 'act', act, on: 'Mac' }),
  answered: (id) => host.req({ op: 'answered', id }),
});

async function call(url: string, body?: unknown) {
  const res = await fetch(url, {
    ...(body !== undefined && {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(body),
    }),
    redirect: 'error',
    signal: AbortSignal.timeout(TIMEOUT_MS),
  }).catch((err: unknown) => {
    throw new Away(String(err));
  });
  const said = (await res.json().catch(() => null)) as unknown;
  // Its agent host restarts.
  if (res.status === 503) throw new Away('503');
  if (!res.ok) throw new Error((said as { error?: string } | null)?.error ?? `It answered ${res.status}`);
  return said;
}

export function otherMac(base: string): Target {
  const at = (path: string, params: Record<string, string>) => `${base}${path}?${new URLSearchParams(params)}`;
  return {
    pending: async (chat) =>
      ((await call(at('/api/state', { chat, limit: '0' }))) as { pending?: PendingRequest[] } | null)?.pending ?? [],
    send: (chat, msg) => call(at('/api/cmd', { chat }), msg),
    build: async (chat, run) => (await call(at('/api/build/run', { chat, run }))) as BuildView | null,
    act: (chat, run, act) => call(at('/api/build/run', { chat, run }), act),
    answered: async (id) => (await call(at('/api/waiting/answered', { id }))) as Answered | null,
  };
}
