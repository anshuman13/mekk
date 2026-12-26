// What you do with a plan on the stub, with the refusals of server/src/session/build/plan/planActs.ts. The agent's part, the
// changed task and the plan made from it again, comes after one step of /stub/pace.
import type { ReadyTask } from '../../../server/src/board/builds';
import { untilAt } from '../../../shared/build/build';
import { settle } from '../../../server/src/session/build/plan/before';
import { planOf } from '../../../server/src/session/build/plan/fromTasks';
import {
  newCheck,
  readPlan,
  revOf,
  waitsFor,
  writePlanFile,
  type SavedPlan,
} from '../../../server/src/session/build/plan/planFiles';
import { writePlan } from '../../../server/src/session/build/plan/writePlan';
import type { PlanAct } from '../../../shared/protocol';
import { errText } from '../../../shared/util';
import { paceMs } from '../prompt';
import { BACKLOG, CHECK } from './refunds';

type Chat = { id: string; cwd: string; sessionId: string };
type Act<Op extends PlanAct['op']> = Extract<PlanAct, { op: Op }>;
type Wire = {
  // The windows read the plan again.
  read: (chat: Chat, at: number) => void;
  say: (chat: Chat, kind: 'user' | 'assistant', text: string) => void;
  build: (chat: Chat, title: string, night?: { until: number; more?: string }) => void;
};

export const planInput = (cwd: string, chat: string, tasks: ReadyTask[]) => planOf(cwd, [chat], tasks, CHECK);

export class PlanPresses {
  private timer: Timer | undefined;
  // What you said about each task, by chat, which the agent writes there.
  private notes = new Map<string, Map<string, string[]>>();

  constructor(private wire: Wire) {}

  act(chat: Chat, slug: string, a: PlanAct) {
    const saved = readPlan(chat.cwd, slug);
    if (!saved) throw new Error('This chat has no such plan');
    if (saved.started) throw new Error('Its build has started. Tell the chat what to change');
    if (a.op === 'approve') this.approve(chat, saved, a);
    else if (a.op === 'notes') throw new Error('This plan has no such drawing');
    else if (a.op === 'settle') {
      settle(saved, newCheck(chat.cwd, saved.plan), a.question, a.answer);
      this.save(chat, saved);
    } else this.change(chat, saved, a);
  }

  private save(chat: Chat, saved: SavedPlan) {
    saved.at = Math.max(Date.now(), saved.at + 1);
    writePlanFile(chat.cwd, saved);
    this.wire.read(chat, saved.at);
  }

  private approve(chat: Chat, saved: SavedPlan, { rev, night }: Act<'approve'>) {
    if (rev !== revOf(saved)) throw new Error('The plan has changed. Look at it again before Build all');
    if (saved.asked) throw new Error('The change you asked for is being made. Wait for this turn to end, or stop it');
    const waits = waitsFor(chat.cwd, saved);
    if (waits) throw new Error(`${waits}. Ask the chat to write the plan again`);
    this.wire.build(chat, saved.plan.title, night && { until: untilAt(night.until), more: night.more });
    this.wire.read(chat, Date.now());
  }

  private change(chat: Chat, saved: SavedPlan, a: Act<'change'>) {
    const part = saved.plan.parts.find((p) => p.id === a.part);
    if (a.screen || (a.part && !part)) throw new Error('This plan has no such part');
    const text = a.text.trim();
    if (!text) throw new Error('Say what should change');
    saved.asked = true;
    this.save(chat, saved);
    this.wire.say(chat, 'user', [part && `About the part "${part.name}":`, text].filter(Boolean).join('\n'));
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      try {
        this.rewrite(chat, saved, part?.card ?? BACKLOG[0].id, text);
      } catch (err) {
        console.error(`stub engine: ${errText(err)}`);
      }
    }, paceMs());
  }

  // The agent's turn: what you said is in the task on the Board, and the plan is made from it again.
  private rewrite(chat: Chat, { plan: { slug } }: SavedPlan, card: string, text: string) {
    const now = readPlan(chat.cwd, slug);
    if (!now || now.started) return;
    const said = this.notes.get(chat.id) ?? new Map<string, string[]>();
    this.notes.set(chat.id, said.set(card, [...(said.get(card) ?? []), text]));
    const tasks = BACKLOG.map((t) => ({
      ...t,
      text: [t.text, ...(said.get(t.id) ?? []).map((x) => `- ${x}`)].join('\n'),
    }));
    const { sessionId, cwd } = chat;
    const { saved } = writePlan({ cwd, chat: sessionId, input: planInput(cwd, sessionId, tasks) });
    this.wire.read(chat, saved.at);
    this.wire.say(chat, 'assistant', 'I changed the task and planned it again.');
  }
}
