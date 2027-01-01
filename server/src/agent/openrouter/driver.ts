import type { Capabilities } from '../../../../shared/protocol.js';
import type { RouterModel } from '../../../../shared/workspace/openrouter.js';
import type { LiveHost } from '../liveText.js';
import { type Limits, limits, limitText } from '../loop/limits.js';
import { runLoop } from '../loop/loop.js';
import { span } from '../loop/send.js';
import { sizeOf } from '../loop/size.js';
import { type LoopEnd, type LoopTools, SendError, type UserMessage } from '../loop/types.js';
import type { AgentDriver, AgentHost, TurnResult } from '../types.js';
import { extraBytes, openRouterSend } from './request.js';
import { openChat } from './saved.js';
import { explicitChoice, requestModel, turnChoice, withoutKey } from './settings.js';
import type { RouterTools } from './tools.js';

async function unsupported(): Promise<never> {
  throw new Error('Unsupported in native OpenRouter');
}

const REVIEW = 'Review the unknown tool outcome and use /clear before continuing.';
const NOT_SHORTER = "OpenRouter chats can't be shortened yet. Use /clear to start fresh.";

const noTools: LoopTools = {
  problem: () => 'This chat has no tools',
  run: unsupported,
  reads: () => false,
  edits: () => false,
};

export function nativeDriver(
  host: AgentHost,
  tools?: RouterTools,
  budget: Limits = limits,
  resume?: string,
  fork = false,
): AgentDriver {
  let chat = openChat(host.cwd, resume, fork);
  // A task's agent is told itself to look at what a cut-off tool left.
  if (host.task) chat.reviewed();
  let active: AbortController | undefined;
  let closed = false;
  // The messages sent during the turn that it has not read yet.
  let waiting: { id: string; text: string }[] = [];

  const capabilities: Capabilities = {
    attachments: false,
    builds: Boolean(tools),
    rewind: false,
    mcp: false,
    mcpEdit: false,
    connectors: false,
    effort: false,
    stopTask: false,
    subagents: false,
    forkAt: false,
    contextUsage: false,
    addDir: false,
  };

  // The level you chose in this chat. A task has the one of its build.
  const chosen = () => chat.effort ?? (host.task ? host.state.session.effort : null);

  let offered = '';
  // Offers the effort levels of the model, or none when it has none or is not known.
  function offerEffort(model: RouterModel | null) {
    const { efforts, defaultEffort } = model ?? {};
    capabilities.effort = Boolean(efforts);
    const effort = efforts?.find((level) => level === chosen()) ?? defaultEffort ?? null;
    const models = model ? [{ value: model.id, displayName: model.id, description: '', efforts, defaultEffort }] : [];
    const patch = { capabilities: { ...capabilities }, models, ...(efforts && { effort }) };
    const now = JSON.stringify(patch);
    if (now !== offered) host.setSession(patch);
    offered = now;
  }

  async function learnModel() {
    const { choice } = chat;
    if (!choice) return;
    const model = await requestModel(choice, AbortSignal.timeout(20000), false).catch(() => null);
    if (!closed && chat.choice === choice) offerEffort(model);
  }

  const size = () => sizeOf(chat.messages, extraBytes(tools?.schemas));
  const safeTools: LoopTools = tools
    ? {
        ...tools,
        async run(call, signal) {
          const { text, isError } = await tools.run(call, signal);
          return { text: withoutKey(text), isError };
        },
      }
    : noTools;
  // Saves each event before it shows, and a reply once it is whole.
  const shown: LiveHost = {
    pushEvent(ev) {
      if (ev.kind !== 'assistant') chat.event(ev);
      host.pushEvent(ev);
    },
    emit(m) {
      const ev = m.type === 'event' ? m.event : undefined;
      if (ev?.kind === 'assistant' && !ev.streaming && ev.text.trim()) chat.event({ ...ev });
      host.emit(m);
    },
  };

  function start() {
    if (!chat.choice && !resume) {
      const choice = turnChoice();
      chat.setChoice(choice);
      host.setSession({ model: choice.id });
    }
    if (host.state.session.sessionId !== chat.id) host.setSession({ sessionId: chat.id });
    void learnModel();
  }

  // The messages that wait join the turn.
  function take(): UserMessage[] {
    return waiting.splice(0).map(({ id, text }) => {
      host.taken(id);
      const shownAs = host.eventById(id);
      if (shownAs) chat.event(shownAs);
      return { role: 'user', text };
    });
  }

  // The line of the running turn shows the wait, and the lists of chats show the status.
  function waits() {
    let before = '';
    return (wait: { why: string; ms: number } | null) => {
      if (!wait) {
        host.setSession({ retry: null });
        return host.setStatus(before || 'Trying again');
      }
      before = host.state.status;
      // How long comes first, since what OpenRouter says can be long.
      const text = `Trying again in ${span(wait.ms)}. ${wait.why.replace(/\.$/, '')}`;
      host.setSession({ retry: { text, at: Date.now() } });
      host.setStatus(text);
    };
  }

  function loop(signal: AbortSignal) {
    const choice = chat.choice ?? turnChoice();
    if (!chat.choice) chat.setChoice(choice);
    host.setSession({ model: choice.id });
    return runLoop({
      send: openRouterSend({
        choice,
        effort: chosen,
        tools,
        onModel(model, context) {
          offerEffort(model);
          host.setSession({ contextWindow: model.context, context });
        },
      }),
      tools: safeTools,
      limits: budget,
      messages: chat.messages,
      signal,
      chat: shown,
      save: (m) => chat.save(m),
      take,
      waiting: () => waiting.length > 0,
      onWait: waits(),
      extra: extraBytes(tools?.schemas),
    });
  }

  async function turn(signal: AbortSignal): Promise<LoopEnd> {
    const run = await loop(signal);
    // One that came after the loop looked last. From here to the turn's result nothing waits, so none falls between.
    if (run.end !== 'done' || !waiting.length) return run;
    for (const message of take()) chat.say(message.text);
    const more = await turn(signal);
    const cost = run.cost === null && more.cost === null ? null : (run.cost ?? 0) + (more.cost ?? 0);
    return { ...more, input: run.input + more.input, output: run.output + more.output, cost };
  }

  async function send(text: string, userId?: string) {
    const controller = new AbortController();
    active = controller;
    const id = crypto.randomUUID();
    let result: TurnResult;
    let started = false;
    try {
      if (chat.review) throw new SendError(REVIEW);
      chat.start(id);
      started = true;
      chat.say(text, (userId && host.eventById(userId)) || { kind: 'user', id: userId ?? id, text, at: Date.now() });
      result = resultOf(id, await turn(controller.signal), budget, chat.choice?.id);
      host.setSession({ context: size() });
    } catch (error) {
      result = { id, ok: false, isError: true, text: error instanceof Error ? error.message : String(error) };
    }
    finish(result, started);
  }

  function finish(result: TurnResult, started: boolean) {
    result.at = Date.now();
    const { id, at, interrupted, isError, tokens, costUsd } = result;
    const model = chat.choice?.id;
    const text = interrupted ? '' : result.text;
    try {
      const event = { kind: 'result' as const, id, at, text, isError: !interrupted && isError, tokens, costUsd, model };
      if (started) chat.end(id, event);
    } catch (error) {
      const why = error instanceof Error ? error.message : String(error);
      result = { ...result, ok: false, isError: true, text: `Could not save this chat: ${why}` };
    }
    if (result.ok || tokens) host.system(usageLine(model, result));
    // From here on a message starts a turn of its own.
    active = undefined;
    host.turnResult(result);
  }

  async function buildBlocked() {
    if (!tools) return 'Builds need workspace tools';
    try {
      const model = await requestModel(chat.choice ?? turnChoice(), AbortSignal.timeout(20000));
      return model.tools ? null : `${model.id} has no tool support, so it cannot build`;
    } catch (error) {
      const text = error instanceof Error ? error.message : '';
      return /^(Select an OpenRouter|OpenRouter (key|catalog)|Model unavailable)/.test(text)
        ? text
        : 'OpenRouter model unavailable';
    }
  }

  // The session has the messages that wait back by then.
  function stop() {
    waiting = [];
    active?.abort();
  }

  return {
    provider: 'openrouter',
    account: 'main',
    unattended: false,
    instructionFiles: [],
    capabilities,
    get attached() {
      return !closed;
    },
    joinsTurn: true,
    accounts: () => [],
    setAccount() {
      throw new Error('Unsupported account');
    },
    limitHit: () => undefined,
    start,
    send(text, userId, priority) {
      if (closed) throw new Error('OpenRouter unavailable');
      if (active && priority === 'next' && userId) return void waiting.push({ id: userId, text });
      if (active) throw new Error('OpenRouter unavailable');
      void send(text, userId);
    },
    dropInput() {
      waiting = [];
      return 0;
    },
    async takeBack(id) {
      const before = waiting.length;
      waiting = waiting.filter((m) => m.id !== id);
      return waiting.length < before;
    },
    buildBlocked,
    compactEndsTurn: true,
    compact() {
      host.compactFailed(NOT_SHORTER);
      host.turnEnded();
    },
    clear() {
      const { choice, effort } = chat;
      chat = openChat(host.cwd);
      if (choice) chat.setChoice(choice);
      if (effort) chat.setEffort(effort);
      start();
      host.setSession({ context: 0 });
      host.turnResult({ id: crypto.randomUUID(), ok: true, isError: false, text: '' });
    },
    command: () => false,
    review: () => host.turnResult({ id: crypto.randomUUID(), ok: false, isError: true, text: 'Review unavailable' }),
    interrupt: async () => stop(),
    async setModel(value) {
      // The menu lists the model the chat has by its bare id, and picking it again needs no new consent.
      if (value === chat.choice?.id) return { model: value };
      if (active || chat.review) throw new Error('Finish or review the current turn first');
      const selected = explicitChoice(value);
      chat.setChoice(selected);
      void learnModel();
      return { model: selected.id };
    },
    setEffort: async (level) => chat.setEffort(level),
    // The tools read it from the session.
    setPermissionMode: async () => undefined,
    allow: async () => false,
    rewind: unsupported,
    pointBefore: unsupported,
    goTo: () => undefined,
    forkAt: unsupported,
    stopTask: async () => false,
    mcpStatus: async () => null,
    reconnectMcp: unsupported,
    toggleMcp: unsupported,
    addMcp: unsupported,
    loginMcp: unsupported,
    async loadHistory() {
      if (!resume) return null;
      host.setSession({ model: chat.choice?.id ?? null });
      return { events: [...chat.events], context: size(), cache: null };
    },
    watchHistory: () => undefined,
    settled: () => undefined,
    kill: stop,
    close() {
      closed = true;
      stop();
    },
  };
}

function resultOf(id: string, run: LoopEnd, budget: Limits, model = ''): TurnResult {
  const { end, error, input, output, cost } = run;
  const used = {
    id,
    costUsd: cost,
    ...(input + output > 0 && { tokens: { model, input, output, cachedInput: 0, cacheWrite: 0, reasoning: 0 } }),
  };
  if (end === 'done') return { ...used, ok: true, isError: false, text: run.text };
  const failed = { ...used, ok: false, isError: true };
  if (end === 'stopped') return { ...failed, interrupted: true, text: 'Stopped' };
  if (end !== 'failed') return { ...failed, text: limitText(end, budget) };
  const passing = error instanceof SendError ? error.passing : undefined;
  return { ...failed, text: error?.message ?? 'The turn failed', ...(passing && { passing }) };
}

function usageLine(model: string | undefined, { tokens, costUsd }: TurnResult) {
  const usage = tokens ? `${tokens.input} in · ${tokens.output} out` : 'Tokens unknown';
  const price = costUsd == null ? 'Cost unknown' : `$${Number(costUsd.toFixed(6))}`;
  return `${model} · ${usage} · ${price}`;
}
