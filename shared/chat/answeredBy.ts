// What a notification says about a request that was answered already, under "Already answered".
// shared/fixtures/answered-by.json holds the cases; the phone suite runs the same ones.

export type Answered = { how: 'allowed' | 'denied' | 'answered' | 'gone'; text?: string; on?: 'Mac' | 'phone' };

const LONGEST = 60;

// Empty when nobody knows, as after a restart.
export function answeredBy(a: Answered | null): string {
  if (!a) return '';
  if (a.how === 'gone') return 'The chat no longer asks.';
  const said = a.how === 'answered' && a.text && a.text.length <= LONGEST ? `chose “${a.text}”` : `${a.how} it`;
  return `You ${said} on the ${a.on ?? 'Mac'}.`;
}
