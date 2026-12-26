// What the second notification says about the chats that wait behind the first one, the longest wait first, and about
// answers for a Mac that is away. shared/fixtures/waiting-line.json holds the cases; the phone suite runs the same ones.

export type KeptFor = { title: string; mac: string };

const NAMED = 3;

function chatsLine(titles: string[]): string {
  if (titles.length < 2) return titles.length ? `${titles[0]} waits too` : '';
  const more = titles.length - NAMED;
  const parts = more > 0 ? [...titles.slice(0, NAMED), `${more} more`] : titles;
  return `${titles.length} more chats wait: ${parts.slice(0, -1).join(', ')} and ${parts.at(-1)}`;
}

function keptLine(kept: KeptFor[]): string {
  if (kept.length < 2) return kept.length ? `Your answer to ${kept[0].title} waits for ${kept[0].mac}` : '';
  const macs = [...new Set(kept.map((k) => k.mac))];
  const names = macs.length > 1 ? `${macs.slice(0, -1).join(', ')} and ${macs.at(-1)}` : macs[0];
  return `${kept.length} answers wait for ${names}`;
}

export const waitingLine = (titles: string[], kept: KeptFor[] = []): string =>
  [chatsLine(titles), keptLine(kept)].filter(Boolean).join('. ');
