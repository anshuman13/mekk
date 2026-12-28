// The quiet nights and the morning after one: the hours and the switches, Mordin's brief, a chat that waits on another
// Mac and what ended in the night. The words are those of the sketch "The morning message and going through it".
import { readQuiet } from '../../shared/node/quiet';
import { type Quiet, quietShape } from '../../shared/quiet';
import { ymd } from '../../shared/util';
import { waitsHead, waitsText } from '../../shared/chat/waitingWords';
import { behindLine } from '../../server/src/integrations/waiting/hours';
import { cardOf } from '../../server/src/integrations/waiting/card';
import type { Ended } from '../../server/src/integrations/waiting/ended';
import { keyOf, type WaitingRow } from '../../server/src/integrations/waiting/rows';
import { putRows } from './hub';
import { at, row, task } from './hubRows';

const NO_FILE = '/dev/null';
const LAPTOP = 'http://laptop.example:7777';
const PARTS = ['person', 'same', 'question', 'command', 'plan', 'failed', 'built'];
const LIN = 'ask-lin';
// The finished build of the engine (engine/chats.ts).
const BUILT = { chat: 'b4', run: 'b4-build1' };

const other = (mac: string, from: string): WaitingRow => ({
  chat: 'w-prices-1',
  title: 'Winter prices',
  mac,
  from,
  since: at(0, '03:10'),
  id: 'w-prices',
  ask: 'w-prices',
  asks: ['w-prices'],
  text: 'Can it run this command?',
  detail: 'bun scripts/prices.ts --dry',
  buttons: [
    { id: 'deny', label: 'Deny' },
    { id: 'allow', label: 'Allow' },
  ],
});

const LINES: Record<string, [key: string, title: string, why: string]> = {
  person: [`task:work:${LIN}`, 'Answer Lin about Friday', 'Lin needs an answer by noon.'],
  same: ['same:design', 'Three people ask for the design files', 'They wait in #design.'],
  question: ['chat:w-question-1', waitsHead('Gift cards', 'question'), 'Should a gift card expire?'],
  command: ['chat:w-prices-1', waitsHead('Winter prices', 'request'), 'Can it run this command?'],
  plan: ['chat:w-plan-1', waitsHead('Tidy the price rules', 'plan'), waitsText('plan', '')],
  failed: ['failed:c3', 'Stock import failed', 'It stopped at 02:14. The connection was lost.'],
  built: [`built:${BUILT.run}`, 'Online booking is built', 'Five screens to look at. One task was set aside.'],
};

const lin = () =>
  task(LIN, 'Reply to Lin about Friday', {
    source: 'slack',
    people: 'Lin · DM',
    source_url: 'https://slack.example.com/archives/lin',
    status: 'suggested',
    days: 0.2,
    text: 'Can the bikes be ready by three?',
    draft: 'Yes, all four are ready by two.',
  });

// Three people who ask the same and get one reply.
const same = () =>
  ['Ada Lovelace', 'Alan Turing', 'Grace Hopper'].map((who, i) =>
    task(`ask-same-${i}`, `Give ${who} the design files`, {
      source: 'slack',
      people: `${who} · #design`,
      source_url: `https://slack.example.com/archives/C1/p179620255083716${i}`,
      status: 'open',
      days: 0.3,
      text: 'Can I open the design files?',
      same_ask: JSON.stringify({
        key: 'design',
        name: 'Design files',
        ask: 'Can I open the design files?',
        reply: 'They are shared with you now. Say so if a file is missing.',
      }),
    }),
  );

export class StubMorning {
  private quiet: Quiet = readQuiet(NO_FILE);
  private kinds = { needs: true, finished: true, failed: true };
  private behind = false;
  private rows: WaitingRow[] = [];
  private ended: Ended = { failed: [], built: [] };

  // `setWaits` makes chats of this Mac wait (waits.ts).
  constructor(private setWaits: (names: string[]) => boolean) {}

  // Whether the build that ended is in this chat, which is then in the list of chats.
  endedIn = (chat: string) => this.ended.built.some((b) => b.chat === chat);

  // `on`, `off`, `ring`, `22 7`, or `behind` for a device that still has the old hours.
  setQuiet(body: string) {
    const [word, to] = body.trim().split(/\s+/);
    const next = {
      ...this.quiet,
      ...(word === 'off' || word === 'on' ? { on: word === 'on' } : {}),
      ...(word === 'ring' && { ring: true }),
      ...(to && { from: Number(word), to: Number(to) }),
      at: Date.now(),
    };
    if (!quietShape.safeParse(next).success || !(to || ['on', 'off', 'ring', 'behind'].includes(word))) return false;
    this.behind = word === 'behind';
    this.quiet = next;
    return true;
  }

  // Some of PARTS, all without a word, or `none`. The first word can be the address and the name of the other Mac.
  set(body: string) {
    const words = body.split(/\s+/).filter(Boolean);
    const there = words[0]?.startsWith('http') ? words.splice(0, 2) : undefined;
    const [from, mac] = there ?? [LAPTOP, 'Laptop'];
    const named = words.length ? words.filter((w) => w !== 'none') : PARTS;
    if (named.some((n) => !PARTS.includes(n))) return false;
    this.setWaits(named.filter((n) => n === 'question' || n === 'plan'));
    this.rows = named.includes('command') ? [other(mac, from)] : [];
    // What ended is on this Mac, or on the other one when its address was given.
    const chat = { ...(there ? { mac, from } : { mac: 'Studio' }), at: at(0, '02:14') };
    this.ended = {
      failed: named.includes('failed')
        ? [{ ...chat, chat: 'c3', title: 'Stock import', line: 'The connection was lost' }]
        : [],
      built: named.includes('built') ? [{ ...chat, ...BUILT, title: 'Online booking', line: LINES.built[2] }] : [],
    };
    const lines = PARTS.filter((n) => named.includes(n)).map((n, i) => {
      const [key, title, why] = LINES[n];
      const chats = key.startsWith('chat:') ? { chats: [key.slice('chat:'.length)] } : {};
      return { section: 'chats', key, n: i, title, why, ...chats };
    });
    const now = Date.now();
    putRows([
      ...(named.includes('person') ? [lin()] : []),
      ...(named.includes('same') ? same() : []),
      row('briefs', `morning:${ymd(now)}`, now, {
        kind: 'morning',
        from_at: at(0),
        to_at: now,
        rows: JSON.stringify(lines),
      }),
    ]);
    return true;
  }

  private page = () => ({
    quiet: this.quiet,
    waits: behindLine(this.behind ? ['Studio'] : []),
    kinds: this.kinds,
  });

  private press(body: string) {
    const { row: key, request } = JSON.parse(body) as { row: string; request: string };
    const left = this.rows.filter((r) => keyOf(r) !== key || r.id !== request);
    if (left.length === this.rows.length) return Response.json({ error: 'This request is gone' }, { status: 410 });
    this.rows = left;
    return Response.json({ ok: true });
  }

  reply(method: string, path: string, body: string): Response | undefined {
    if (path === '/api/quiet') {
      if (method === 'POST') this.quiet = { ...this.quiet, at: Date.now(), ...(JSON.parse(body) as Partial<Quiet>) };
      return Response.json(this.page());
    }
    if (path === '/api/quiet/kinds') {
      this.kinds = { ...this.kinds, ...(JSON.parse(body) as object) };
      return Response.json(this.page());
    }
    if (path === '/api/waiting/others')
      return Response.json({ rows: this.rows.map((r) => cardOf(r, r.from ?? '')), ...this.ended });
    if (path === '/api/waiting/press') return this.press(body);
    if (path === '/api/morning/opened') return Response.json({ ok: true });
    return undefined;
  }
}
