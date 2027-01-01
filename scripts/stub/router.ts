// The stub's OpenRouter: a few models with a price, without one and free, a key that is only remembered as there or not,
// and the stars and the model that are picked. POST /stub/router with "away" makes OpenRouter stop answering, "no-key"
// takes the key away and "" puts both right. "busy" has the open chat wait to ask it again, until "".
import type { RouterModel, RouterSettings } from '../../shared/workspace/openrouter';

const model = (id: string, input: number, output: number, context = 128_000): RouterModel => ({
  id,
  billing: input ? 'paid' : 'free',
  context,
  tools: true,
  pricing: { prompt: (input / 1e6).toFixed(9), completion: (output / 1e6).toFixed(9) },
});
const models: RouterModel[] = [
  model('millstone/rye-large', 0.4, 1.6),
  model('fieldhouse/oat-coder', 0.15, 0.6, 200_000),
  model('millstone/barley-mini:free', 0, 0),
  model('northmill/spelt-70', 0.9, 2.7),
  { ...model('northmill/wheat-preview', 1, 1), billing: 'unknown', pricing: {} },
  model('fieldhouse/malt-chat', 0.05, 0.2, 64_000),
  model('sandstone/durum-pro', 2, 8, 1_000_000),
  model('sandstone/emmer-small:free', 0, 0),
  model('millstone/rye-small', 0.1, 0.3),
  model('northmill/spelt-20', 0.2, 0.7),
];
let settings: RouterSettings = {
  hasKey: true,
  favorites: ['millstone/rye-large', 'fieldhouse/oat-coder'],
  selection: { id: 'millstone/rye-large', billing: 'paid' },
};
let state = '';

export const router = () => ({
  ...settings,
  chats: 1,
  catalog: { fetchedAt: Date.now() - 3_600_000, stale: state === 'away', models },
});
export const hasRouterKey = () => settings.hasKey;

type Patch = { key?: string | null } & Partial<Omit<RouterSettings, 'hasKey'>>;
export function patchRouter({ key, ...rest }: Patch): RouterSettings {
  settings = { ...settings, ...rest, ...(key !== undefined && { hasKey: !!key }) };
  return settings;
}

export const isBusy = () => state === 'busy';
// Returns the state before.
export function setRouter(next: string): string {
  const was = state;
  state = next;
  settings.hasKey = state !== 'no-key';
  return was;
}
