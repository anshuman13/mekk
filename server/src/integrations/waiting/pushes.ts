import path from 'node:path';
import { STEP_FROM } from '../../../../shared/build/build.js';
import { readJsonSync, writeJsonSync } from '../../../../shared/node/json.js';
import type { pushNtfy } from '../../../../shared/node/ntfy.js';
import type { PushExtra } from '../../../../shared/node/pushPayload.js';
import type { PendingRequest } from '../../../../shared/protocol.js';
import { providerLabel } from '../../../../shared/workspace/providers.js';
import { STATE_DIR } from '../../config.js';
import { log } from '../../log.js';
import type { BuildAsks, WaitingRow, Waits } from './rows.js';

// A row with what it was made from. A push has the request itself, as the phone decides by itself what it can show.
export type ToldRow = { row: WaitingRow; waits: Waits; question?: BuildAsks };

type Told = { ask: string; asks: string[] } & Pick<PushExtra, 'target' | 'sessionId' | 'run'>;
type Look = {
  rows: ToldRow[];
  // The chats that wait too but show nowhere, such as one on a screen.
  silent: Waits[];
  rings: (row: WaitingRow) => boolean;
  // You use the desktop app, so the phone makes no sound.
  desktop: boolean;
};

const MAX_LINE = 200;

// The question and the first line of what it is about.
function requestLine(r: PendingRequest) {
  if (r.kind === 'question') return r.questions[0]?.question ?? 'The agent has a question';
  if (r.toolName === 'ExitPlanMode') return r.title;
  const what = typeof r.input.command === 'string' ? r.input.command : r.detail;
  return `${r.title} ${what?.trim().split('\n')[0] ?? ''}`.trim();
}

function questionLine(q: BuildAsks) {
  // The final check has a number no task has.
  return q.kind === 'check' || q.task > STEP_FROM ? q.needs.text : `Task ${q.task}: ${q.needs.text}`;
}

const extraQuestion = (q: BuildAsks): PushExtra['question'] =>
  q.kind === 'check'
    ? { task: 0, ...q.needs, check: true, ...(q.line && { line: q.line }) }
    : { task: q.task, ...q.needs };

function wordsOf({ row, waits, question }: ToldRow) {
  const { live, run, request } = waits;
  const repo = path.basename(live?.cwd ?? run?.cwd ?? '');
  const who = request || !run ? providerLabel(live?.provider) : run.kind === 'build' ? 'Build' : 'Job';
  const line = request ? requestLine(request) : question ? questionLine(question) : row.text;
  return { title: `${who} needs you${repo ? ` in ${repo}` : ''}`, line: line.slice(0, MAX_LINE) };
}

const isTold = (v: unknown): v is Told => {
  const t = v as Partial<Told> | null;
  return typeof t?.ask === 'string' && Array.isArray(t.asks) && typeof t.target?.id === 'string';
};

// Tells the phone of each chat that waits, and when one no longer does, also while Mekk is closed there.
export class Pushes {
  private told: Told[];

  constructor(
    private send: typeof pushNtfy,
    private app: string,
    private file = path.join(STATE_DIR, 'told-phone.json'),
  ) {
    const saved = readJsonSync<unknown>(file, []);
    this.told = Array.isArray(saved) ? saved.filter(isTold) : [];
  }

  tell({ rows, silent, rings, desktop }: Look) {
    const waits = (t: Told) =>
      rows.some(({ row }) => row.ask === t.ask) ||
      silent.some((w) => w.chat === t.target?.id && w.asks.some((a) => t.ask === a || t.ask.startsWith(`${a}:`)));
    const gone = this.told.filter((t) => !waits(t));
    for (const { asks: _, ...t } of gone) void this.send('', '', '', '', '', { kind: 'answered', ...t });

    const known = ({ row }: ToldRow) =>
      this.told.some(
        (t) => t.ask === row.ask && t.target?.id === row.chat && row.asks.every((a) => t.asks.includes(a)),
      );
    const fresh = rows.filter((r) => !known(r));
    for (const r of fresh) this.push(r, desktop || !rings(r.row));

    if (!gone.length && !fresh.length) return;
    const again = new Set(fresh.map((r) => r.row.ask));
    this.told = [...this.told.filter((t) => !gone.includes(t) && !again.has(t.ask)), ...fresh.map(toldOf)];
    try {
      writeJsonSync(this.file, this.told);
    } catch (err) {
      log('waiting', 'could not save what the phone was told', err);
    }
  }

  private push(asked: ToldRow, quiet: boolean) {
    const { row, waits, question } = asked;
    const { title, line } = wordsOf(asked);
    void this.send(title, row.title, line, `${this.app}/?chat=${row.chat}`, '', {
      kind: 'needs',
      ...toldOf(asked),
      at: row.since,
      ...(quiet && { quiet }),
      ...(row.ofTask && { ofTask: true as const }),
      ...(waits.request && { request: waits.request }),
      ...(question && { question: extraQuestion(question) }),
    });
  }
}

const toldOf = ({ row, waits }: ToldRow): Told => ({
  ask: row.ask,
  asks: row.asks,
  target: { type: 'chat', id: row.chat },
  ...(waits.sessionId && { sessionId: waits.sessionId }),
  ...(!waits.request && waits.run && { run: waits.run.id }),
});
