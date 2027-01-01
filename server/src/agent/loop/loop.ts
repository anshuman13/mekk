import { type CallCounts, closeCalls, newCounts, runCalls } from './calls.js';
import { showReplies } from './replyText.js';
import { request } from './send.js';
import { Spent } from './spent.js';
import { showThinking } from './thinking.js';
import { type Limit, LimitReached, type Loop, type LoopEnd, type Message, type Reply } from './types.js';

const CUT_OFF =
  'Your reply was cut off by its length limit. Go on exactly where it stopped, without repeating anything.';
const CUT_OFF_IN_CALL =
  'Your reply was cut off by its length limit inside a tool call, so that call did not run. Send it again, in smaller parts when it is long.';
const LAST_STEP =
  'This turn is at its step limit, so no more tools can run. Say in a few lines what is done and what is left.';

type End = 'done' | Limit | null;

type Turn = Loop & {
  spent: Spent;
  replies: ReturnType<typeof showReplies>;
  callCounts: CallCounts;
  cutOffs: number;
  emptyReplies: number;
};

export async function runLoop(loop: Loop): Promise<LoopEnd> {
  const turn: Turn = {
    ...loop,
    spent: new Spent(loop.limits),
    replies: showReplies(loop.chat),
    callCounts: newCounts(),
    cutOffs: 0,
    emptyReplies: 0,
  };

  let result: Pick<LoopEnd, 'end' | 'error'>;
  try {
    result = { end: await runSteps(turn) };
  } catch (error) {
    result = endOfError(turn, error);
  }

  closeTurn(turn, result.end === 'stopped' ? 'Stopped' : 'Not run: the turn ended before it.');

  const { input, output, cost } = turn.spent;
  return { ...result, text: turn.replies.last(), input, output, cost };
}

async function runSteps(turn: Turn): Promise<'done' | Limit> {
  const { steps } = turn.limits;

  for (let step = 1; step <= steps; step++) {
    const reply = await ask(turn, { tools: true });
    const end = await handleReply(turn, reply, step === steps);
    if (end) return end;
  }

  await askForSummary(turn);
  return 'steps';
}

async function ask(turn: Turn, { tools }: { tools: boolean }): Promise<Reply> {
  const thinking = showThinking(turn.chat);
  let text = '';

  try {
    const reply = await request({
      ...turn,
      tools,
      onReasoning: thinking.add,
      onText(more) {
        thinking.show();
        turn.replies.add(more);
        text += more;
      },
      onDrop() {
        thinking.drop();
        turn.replies.restart();
        text = '';
      },
    });
    thinking.show();
    return reply;
  } catch (error) {
    if (text.trim()) {
      addMessage(turn, { role: 'assistant', text, calls: [] });
      turn.replies.remember(text);
    }
    throw error;
  }
}

async function handleReply(turn: Turn, reply: Reply, isLastStep: boolean): Promise<End> {
  if (reply.cut) return handleCutOff(turn, reply);
  turn.cutOffs = 0;

  const isEmpty = !reply.text.trim() && !reply.calls.length;
  if (isEmpty) return handleEmpty(turn);
  turn.emptyReplies = 0;

  addReply(turn, reply, reply.calls);
  turn.replies.finish(reply.text);

  if (!reply.calls.length && !turn.waiting()) return 'done';

  const limit = turn.spent.over();
  if (limit) return limit;

  const end = await runCalls({ ...turn, counts: turn.callCounts, add: (m) => addMessage(turn, m) }, reply.calls);
  if (end) return end;

  if (!isLastStep) for (const message of turn.take()) addMessage(turn, message);
  return null;
}

function handleCutOff(turn: Turn, reply: Reply): End {
  const inCall = reply.calls.length > 0;

  if (reply.text.trim()) addReply(turn, reply, []);

  if (inCall) turn.replies.finish(reply.text);
  else turn.replies.keepOpen(reply.text);

  turn.cutOffs++;
  if (turn.cutOffs > turn.limits.cutOffs) return 'cut';

  addMessage(turn, { role: 'user', text: inCall ? CUT_OFF_IN_CALL : CUT_OFF });
  return turn.spent.over();
}

function handleEmpty(turn: Turn): End {
  turn.emptyReplies++;
  if (turn.emptyReplies > turn.limits.emptyReplies) return 'empty';
  return turn.spent.over();
}

async function askForSummary(turn: Turn) {
  addMessage(turn, { role: 'user', text: LAST_STEP });
  try {
    const { text, usage } = await ask(turn, { tools: false });
    if (!text.trim()) return;
    addMessage(turn, { role: 'assistant', text, calls: [], usage });
    turn.replies.finish(text);
  } catch (error) {
    if (turn.signal.aborted) throw error;
  }
}

function endOfError(turn: Turn, error: unknown): Pick<LoopEnd, 'end' | 'error'> {
  if (turn.signal.aborted) return { end: 'stopped' };
  if (error instanceof LimitReached) return { end: error.limit };
  return { end: 'failed', error: error instanceof Error ? error : new Error(String(error)) };
}

function closeTurn(turn: Turn, why: string) {
  for (const message of closeCalls(turn.messages, why)) addMessage(turn, message);
  turn.replies.end();
}

function addReply(turn: Turn, { text, reasoning, usage }: Reply, calls: Reply['calls']) {
  addMessage(turn, { role: 'assistant', text, calls, ...(reasoning !== undefined && { reasoning }), usage });
}

function addMessage(turn: Turn, message: Message) {
  turn.messages.push(message);
  turn.save(message);
}
