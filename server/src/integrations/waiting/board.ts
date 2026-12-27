import type {
  BoardWait,
  BuildFeature,
  BuildQuestion,
  BuildView,
  ChatRun,
  LiveChat,
} from '../../../../shared/protocol.js';
import { errText } from '../../../../shared/util.js';
import type { Host } from '../../host/client.js';
import { log } from '../../log.js';
import { isReady, newestPlan } from '../../session/build/plan/planFiles.js';
import { STOPPED_BY_YOU } from '../../session/build/runs.js';

// What waits for you among the builds and plans that are made from tasks of the Board, on this Mac. A question of a build
// for the night is there at once: it rings in the morning, but whoever opens the Board wants to know it.

const ORDER: BoardWait['kind'][] = ['question', 'failed', 'built', 'plan'];
const KEPT = 50;

export const inOrder = (rows: BoardWait[]) =>
  [...rows].sort((a, b) => ORDER.indexOf(a.kind) - ORDER.indexOf(b.kind) || a.at - b.at);

type Part = { card?: string; name: string };
type OfCard<P extends Part> = P & { card: string };
const withCard = <P extends Part>(parts: P[]) => parts.filter((p): p is OfCard<P> => Boolean(p.card));

function wait(
  kind: BoardWait['kind'],
  parts: OfCard<Part>[],
  [one, several]: [string, string],
  rest: Omit<BoardWait, 'kind' | 'cards' | 'head'>,
): BoardWait[] {
  const [first, ...more] = parts;
  if (!first) return [];
  const head = more.length ? `${first.name} and ${more.length} more ${several}` : `${first.name} ${one}`;
  return [{ kind, cards: parts.map((p) => p.card), head, ...rest }];
}

const isDone = (p: BuildFeature) => p.state === 'done';

function askedOf(view: BuildView, q: BuildQuestion) {
  if (q.kind === 'check') return view.parts.filter((p) => !isDone(p));
  const step = view.steps.find((s) => s.n === q.task)?.feature;
  return view.parts.filter((p) => p.tasks.includes(q.task) || p.id === step);
}

function questions(view: BuildView, r: ChatRun, at: number) {
  const asked = r.rounds.filter((x) => x.outcome === 'question').at(-1)?.at ?? at;
  return view.questions.flatMap((q) =>
    wait('question', withCard(askedOf(view, q)), ['has a question', 'have a question'], {
      text: q.needs.text,
      button: 'Answer',
      chat: r.chatId,
      run: r.id,
      at: asked,
    }),
  );
}

function ended(view: BuildView, r: ChatRun, at: number) {
  const parts = withCard(view.parts);
  const failed = parts.filter((p) => p.notBuilt && !p.notBuilt.out);
  const built = parts.filter((p) => isDone(p) && !failed.includes(p));
  const place = { chat: r.chatId, run: r.id, at };
  return [
    ...wait('failed', failed, ['was not built', 'were not built'], {
      text: failed[0]?.notBuilt?.why ?? '',
      button: 'See why',
      ...place,
    }),
    ...wait('built', built, ['is built', 'are built'], {
      text: 'See what works now and how to try it.',
      button: 'Open it',
      ...place,
    }),
  ];
}

function plan(c: LiveChat): BoardWait[] {
  if (!c.asks?.some((a) => a.startsWith('plan:'))) return [];
  const saved = newestPlan(
    c.cwd,
    [c.firstSession, c.sessionId].filter((s) => s),
  );
  if (!saved || !isReady(saved)) return [];
  return wait('plan', withCard(saved.plan.parts), ['has a plan', 'have a plan'], {
    text: 'Read it before it starts.',
    button: 'Read the plan',
    chat: c.id,
    at: saved.said ?? c.lastActive,
  });
}

export class BoardWaits {
  // By build and what it is at, so each is read once per change.
  private known = new Map<string, BuildView | null>();

  constructor(private host: Pick<Host, 'req'>) {}

  async read(chats: Map<string, LiveChat>, runs: ChatRun[]): Promise<BoardWait[]> {
    const builds = await Promise.all(runs.map((r) => this.ofBuild(r, chats.get(r.chatId))));
    return inOrder([...builds.flat(), ...[...chats.values()].flatMap(plan)]);
  }

  private async ofBuild(r: ChatRun, chat?: LiveChat): Promise<BoardWait[]> {
    if (!r.engine) return [];
    return r.state === 'done' ? this.ofEnded(r, chat) : this.ofGoing(r, chat);
  }

  private async ofEnded(r: ChatRun, chat?: LiveChat) {
    if (!chat?.unseen || r.why === STOPPED_BY_YOU) return [];
    const view = await this.view(r, r.endedAt);
    return view ? ended(view, r, r.endedAt ?? chat.lastActive) : [];
  }

  private async ofGoing(r: ChatRun, chat?: LiveChat) {
    // The agent of a task asks for something, which the run itself does not say.
    const request = chat?.run?.id === r.id && (chat.ofTask || chat.quiet) ? (chat.request?.id ?? '') : undefined;
    if (!r.needsYou && request === undefined) return [];
    const asks = r.rounds.filter((x) => x.outcome === 'question');
    const view = await this.view(r, [request, chat?.pending, asks]);
    return view ? questions(view, r, chat?.lastActive ?? r.startedAt) : [];
  }

  private async view(r: ChatRun, at: unknown) {
    const key = JSON.stringify([r.id, r.state, r.specAt, at]);
    const known = this.known.get(key);
    if (known !== undefined) return known;
    try {
      const view = await this.host.req<BuildView | null>({ op: 'build', id: r.chatId, run: r.id, ask: 'view' });
      this.keep(key, view);
      return view;
    } catch (err) {
      const why = errText(err);
      log('waiting', `could not read build ${r.id} for the Board: ${why}`);
      // The chat of the build is closed. A host that is away is asked again.
      if (!why.startsWith('The agent host')) this.keep(key, null);
      return null;
    }
  }

  private keep(key: string, view: BuildView | null) {
    if (this.known.size >= KEPT) this.known.clear();
    this.known.set(key, view);
  }
}
