// Chats that wait for you, for the notifications of both apps: their rows, their requests and what an answer does. The
// words are those of the sketch "When a chat needs you".
import type { ClientMessage, LiveChat, PendingRequest } from '../../shared/protocol';
import { answeredOf, noteAnswered } from '../../server/src/integrations/waiting/answered';
import type { OwnRows } from '../../server/src/integrations/waiting/peers';
import { rowOf, waitsOf } from '../../server/src/integrations/waiting/rows';
import { ownStream } from '../../server/src/integrations/waiting/stream';

const permission = (id: string, title: string, toolName: string, input: Record<string, unknown>): PendingRequest => ({
  id,
  kind: 'permission',
  toolName,
  title,
  input,
  canAlwaysAllow: true,
});

const lines = (count: number, word: string) => Array.from({ length: count }, (_, i) => `${word} ${i}`).join('\n');
const edits = Array.from({ length: 6 }, (_, i) => ({
  file_path: `/repo/prices/week${i + 1}.ts`,
  old_string: lines(i ? 5 : 6, 'old'),
  new_string: lines(14, 'new'),
}));

const CHATS: Record<string, { title: string; request: PendingRequest }> = {
  command: {
    title: 'Online booking',
    request: permission('w-command', 'Can it run this command?', 'Bash', { command: 'bun scripts/prices.ts --dry' }),
  },
  question: {
    title: 'Gift cards',
    request: {
      id: 'w-question',
      kind: 'question',
      questions: [
        {
          question: 'Should a gift card expire?',
          header: 'Expiry',
          options: [
            { label: 'After 2 years', description: '' },
            { label: 'Never', description: '' },
          ],
        },
      ],
    },
  },
  plan: {
    title: 'Tidy the price rules',
    request: permission('w-plan', 'The plan is ready', 'ExitPlanMode', { plan: '# Tidy the price rules' }),
  },
  files: {
    title: 'Online booking',
    request: permission('w-files', 'Can it change these files?', 'MultiEdit', { edits }),
  },
};
export const WAITS = Object.keys(CHATS);

const START = Date.now() - 600_000;

export class WaitingChats {
  // By name, with how often it was set: the same request rings again then.
  private open = new Map<string, PendingRequest>();
  private times = 0;
  private followers = new Set<(own: OwnRows) => void>();

  constructor(
    private mac: string,
    private changed: () => void,
  ) {}

  set(names: string[]) {
    if (names.some((n) => !CHATS[n])) return false;
    this.times++;
    this.open = new Map(
      names.map((n) => [n, { ...CHATS[n].request, id: `${CHATS[n].request.id}-${this.times}` } as PendingRequest]),
    );
    this.tell();
    return true;
  }

  rows = (): LiveChat[] =>
    [...this.open].map(([name, request], i) => ({
      id: `w-${name}-1`,
      sessionId: `sw-${name}`,
      title: CHATS[name].title,
      cwd: '/repo',
      provider: 'claude',
      running: true,
      status: 'Working',
      pending: 1,
      asks: [request.id],
      request,
      lastActive: START + i,
    })) as LiveChat[];

  stateOf(id: string | null) {
    const name = WAITS.find((n) => `w-${n}-1` === id);
    if (!name || !id) return undefined;
    const request = this.open.get(name);
    const session = { id, sessionId: `sw-${name}`, title: CHATS[name].title, running: Boolean(request) };
    return { session, pending: request ? [request] : [] };
  }

  // True for a command to one of these chats.
  take(u: URL, body: string) {
    const name = WAITS.find((n) => `w-${n}-1` === u.searchParams.get('chat'));
    if (!name) return false;
    const msg = JSON.parse(body || '{}') as ClientMessage;
    const on = u.searchParams.get('client') === 'phone' ? 'phone' : 'Mac';
    if (msg.type === 'permission') noteAnswered(msg.id, { how: msg.allow ? 'allowed' : 'denied', on });
    else if (msg.type === 'answer') noteAnswered(msg.id, { how: 'answered', on, text: Object.values(msg.answers)[0] });
    else return true;
    if (this.open.get(name)?.id === msg.id) this.open.delete(name);
    this.tell();
    return true;
  }

  reply(req: Request, u: URL): Response | undefined {
    const state = u.pathname === '/api/state' && this.stateOf(u.searchParams.get('chat'));
    if (state) return Response.json(state);
    if (u.pathname === '/api/waiting') return ownStream(req, this.follow);
    if (u.pathname === '/api/waiting/answered') return Response.json(answeredOf(u.searchParams.get('id') ?? ''));
    if (u.pathname === '/api/waiting/desktop') return Response.json({ active: false });
    return undefined;
  }

  private own(): OwnRows {
    const waits = waitsOf(new Map(this.rows().map((c) => [c.id, c])), []);
    return { rows: waits.map((w) => rowOf(w, this.mac)), seen: [] };
  }

  private follow = (tell: (own: OwnRows) => void) => {
    this.followers.add(tell);
    tell(this.own());
    return () => void this.followers.delete(tell);
  };

  private tell() {
    this.changed();
    for (const f of this.followers) f(this.own());
  }
}
