import { needsState } from '../../../../shared/chat/needsYou.js';
import type { MorningEnd } from '../../../../shared/hub/types.js';
import type { BuildView, ChatEvent, ChatRun, LiveChat } from '../../../../shared/protocol.js';
import { numberWord } from '../../../../shared/util.js';
import type { Host } from '../../host/client.js';
import { isQuiet } from '../../host/night/night.js';
import { STOPPED_BY_YOU } from '../../session/build/runs.js';

// What ended on a Mac since the evening before and that you have not opened, for the message of the morning. from: the
// address of the Mac; this Mac without it.
export type Ended = {
  failed: (MorningEnd & { from?: string })[];
  built: (MorningEnd & { from?: string; run: string })[];
};
export const NOTHING_ENDED: Ended = { failed: [], built: [] };

const MAX_LINE = 200;
const LAST_EVENTS = 20;

const many = (n: number, one: string, more: string) => `${numberWord(n)} ${n === 1 ? one : more}`;

export function builtLine(view: Pick<BuildView, 'screens' | 'tasks'>) {
  const screens = view.screens.filter((s) => s.real && !s.accepted).length;
  const aside = view.tasks.filter((t) => t.state === 'aside').length;
  return [
    screens && `${many(screens, 'screen', 'screens')} to look at.`,
    aside && `${many(aside, 'task was', 'tasks were')} set aside.`,
  ]
    .filter(Boolean)
    .join(' ');
}

function failedLine(events: ChatEvent[]) {
  const end = events.filter((e) => e.kind === 'result').at(-1);
  return end?.kind === 'result' ? end.text.trim().split('\n')[0].slice(0, MAX_LINE) : '';
}

// Reads what the live lists do not have, once for each end.
export class Endings {
  private lines = new Map<string, string>();

  constructor(
    private host: Pick<Host, 'req'>,
    private muted: (sessionId: string) => Promise<boolean>,
  ) {}

  async since(from: number, chats: Map<string, LiveChat>, runs: ChatRun[], mac: string, now: number): Promise<Ended> {
    const failedAll = [...chats.values()].filter((c) => c.unseen && needsState(c) === 'failed' && c.lastActive >= from);
    const builtAll = runs.flatMap((r) => {
      const chat = chats.get(r.chatId);
      const ended = r.kind === 'build' && r.state === 'done' && !r.needsYou && r.why !== STOPPED_BY_YOU;
      const news = chat?.unseen && !failedAll.includes(chat) && ended && !isQuiet(r, now);
      return news && r.endedAt && r.endedAt >= from ? [{ chat, r, at: r.endedAt }] : [];
    });
    const failed = await this.loud(failedAll, (c) => c);
    const built = await this.loud(builtAll, (b) => b.chat);
    return {
      failed: await Promise.all(
        failed.map(async (c) => ({
          chat: c.id,
          title: c.title || 'A chat',
          mac,
          line: await this.line(`${c.id} ${c.lastActive}`, () => this.whyFailed(c.id)),
          at: c.lastActive,
        })),
      ),
      built: await Promise.all(
        built.map(async ({ chat, r, at }) => ({
          chat: chat.id,
          run: r.id,
          title: r.title.replace(/^Build: /, ''),
          mac,
          line: await this.line(`${r.id} ${at}`, () => this.whatIsBuilt(r)),
          at,
        })),
      ),
    };
  }

  private async loud<T>(all: T[], chat: (one: T) => LiveChat) {
    const muted = await Promise.all(
      all.map((x) => {
        const { sessionId } = chat(x);
        return sessionId ? this.muted(sessionId).catch(() => false) : false;
      }),
    );
    return all.filter((_, i) => !muted[i]);
  }

  private async line(key: string, read: () => Promise<string>) {
    const known = this.lines.get(key);
    if (known !== undefined) return known;
    const line = await read().catch(() => null);
    if (line === null) return '';
    if (this.lines.size > 100) this.lines.clear();
    this.lines.set(key, line);
    return line;
  }

  private async whyFailed(id: string) {
    const { events } = await this.host.req<{ events?: ChatEvent[] }>({ op: 'state', id, limit: LAST_EVENTS });
    return failedLine(events ?? []);
  }

  private async whatIsBuilt(r: ChatRun) {
    if (!r.engine) return '';
    const view = await this.host.req<BuildView | null>({ op: 'build', id: r.chatId, run: r.id, ask: 'view' });
    return view ? builtLine(view) : '';
  }
}
