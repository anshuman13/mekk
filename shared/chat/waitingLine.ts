// What the second notification says about the chats that wait behind the first one, the longest wait first.
// shared/fixtures/waiting-line.json holds the cases; the phone suite runs the same ones.

const NAMED = 3;

export function waitingLine(titles: string[]): string {
  if (titles.length < 2) return titles.length ? `${titles[0]} waits too` : '';
  const more = titles.length - NAMED;
  const parts = more > 0 ? [...titles.slice(0, NAMED), `${more} more`] : titles;
  return `${titles.length} more chats wait: ${parts.slice(0, -1).join(', ')} and ${parts.at(-1)}`;
}
