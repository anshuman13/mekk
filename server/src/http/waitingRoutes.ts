import { z } from 'zod';
import { failed } from '../../../shared/node/json.js';
import { ownStream } from '../integrations/waiting/stream.js';
import { entry, type Ctx, type Entry, type RouteDeps } from './routeTypes.js';

const press = z.object({
  place: z.enum(['waiting-first', 'waiting-line']),
  row: z.string().max(500).optional(),
  request: z.string().max(500).optional(),
  button: z.string().min(1).max(50),
  text: z.string().max(100_000).optional(),
});

const fromHere = (ip: string) => ip === '127.0.0.1' || ip === '::1';

export function waitingRoutes(d: RouteDeps): Record<string, Entry<Ctx>> {
  return {
    // The chats that wait on this Mac, for another Mac (?peer=1). It is no app: nobody looks at a chat with it.
    'GET /api/waiting': entry(({ req }) => ownStream(req, d.waiting.follow)),
    'GET /api/waiting/answered': entry(({ url }) =>
      d.host.req({ op: 'answered', id: url.searchParams.get('id') ?? '' }),
    ),
    'GET /api/waiting/desktop': entry(() => ({ active: d.waiting.desktop() })),
    // What waits on all Macs, for the menu bar app of this one.
    'GET /api/waiting/list': entry(({ ip }) =>
      fromHere(ip) ? { rows: d.waiting.list() } : failed(403, 'Only from this Mac'),
    ),
    // A press on a notification of this Mac, from the menu bar app.
    'POST /api/waiting/answer': entry(({ ip, body }) => {
      if (!fromHere(ip)) return failed(403, 'Only from this Mac');
      return d.waiting.press(body) ? { ok: true } : failed(410, 'This request is gone');
    }, press),
  };
}
