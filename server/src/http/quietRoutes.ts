import { z } from 'zod';
import { quietHours, quietShape } from '../../../shared/quiet.js';
import { behindLine } from '../integrations/waiting/hours.js';
import { loadSettings, noticeKinds, saveSettings } from '../settings.js';
import { entry, type Ctx, type Entry, type RouteDeps } from './routeTypes.js';

const twoHours = (h: { from: number; to: number }) => h.from !== h.to;
const kinds = z.object({ needs: z.boolean(), finished: z.boolean(), failed: z.boolean() }).partial();

export function quietRoutes(d: RouteDeps): Record<string, Entry<Ctx>> {
  const hours = () => d.waiting.hours;
  // waits: says which devices still have older hours, empty when none does. kinds: the switches of this Mac.
  const page = () => ({ quiet: hours().read(), waits: behindLine(hours().behind()), kinds: noticeKinds() });
  return {
    // The phone names the hours it has with `at`.
    'GET /api/quiet': entry(({ url }) => {
      const at = Number(url.searchParams.get('at') ?? Number.NaN);
      if (Number.isSafeInteger(at) && at >= 0) hours().phoneHas(at);
      return page();
    }),
    // With `at` it is a change made on the phone, maybe a while ago, and a newer one stays.
    'POST /api/quiet': entry(
      async ({ body }) => {
        if ('at' in body) {
          hours().phoneHas(body.at);
          await hours().take(body);
        } else await hours().change(body);
        await hours().settled();
        return page();
      },
      z.union([quietShape.refine(twoHours), quietHours.strict().refine(twoHours)]),
    ),
    'POST /api/quiet/kinds': entry(async ({ body }) => {
      const s = loadSettings();
      await saveSettings({ ...s, notices: { ...s.notices, ...body } });
      return page();
    }, kinds),
  };
}
