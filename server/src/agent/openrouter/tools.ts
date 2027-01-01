import { z } from 'zod';
import type { AgentHost } from '../types.js';
import { statusTool } from '../tools/status.js';
import { TASK_TOOLS } from '../tools/task.js';
import { mcpReply } from '../tools/mcp.js';
import type { Call, LoopTools } from '../loop/types.js';
import type { RouterRequest, ToolSchema } from './request.js';
import { gitCommit, workspace } from './workspace.js';

const file_path = z
  .string()
  .max(512)
  .regex(
    /^(\.(?:mekk|agentview)\/specs\/[a-zA-Z0-9_-][a-zA-Z0-9_.-]*\.md|[a-zA-Z0-9_-][a-zA-Z0-9_.-]*(\/[a-zA-Z0-9_-][a-zA-Z0-9_.-]*)*)$/,
  )
  .refine(
    (p) => !/(secret|credential|password|token|^env$|id_rsa|id_ed25519|\.(env|pem|key|p12|pfx)$)/i.test(p),
    'This file may hold secrets',
  );
const read = z.strictObject({ file_path });
const edit = read.extend({ old_string: z.string().min(1).max(16000), new_string: z.string().max(16000) });
const grep = read.extend({ pattern: z.string().min(1).max(256) });
const shell = z.strictObject({
  command: z
    .string()
    .max(520)
    .regex(/^(pwd|wc -l [^\s]+)$/),
});
const commit = z.strictObject({ message: z.string().regex(/^\w[\w ,.:()'-]{0,49}$/) });
const status = z.strictObject(statusTool.schema).omit({ agent: true });
const mcpName = 'mcp__workspace__read';
const OWN = 'mcp__mekk__';
const WRITES = new Set(['Edit', 'Commit']);
export type RouterTools = LoopTools & NonNullable<RouterRequest['tools']>;
const SPEC_EDIT = /"file_path"\s*:\s*"\.(?:mekk|agentview)\//;
const failed = (text: string) => ({ text, isError: true });
const success = (text: string) => ({ text, isError: false });

function toolPath(name: string, input: Record<string, string>) {
  if (name === 'Commit') return '';
  if (name !== 'Bash') return input.file_path;
  return input.command === 'pwd' ? '' : file_path.parse(input.command.slice(6));
}
export function routerTools(host: AgentHost, deadline = 60000): RouterTools {
  const cwd = host.cwd;
  let at = '';
  let runAt: ReturnType<typeof workspace> | undefined;
  const folder = () => host.tree?.folder ?? cwd;
  // The chat's worktree once it has one; specs stay in the main checkout.
  const run: ReturnType<typeof workspace> = (op, path, ...rest) => {
    const shared = host.tree && /^\.(?:mekk|agentview)\//.test(path) && host.tree.linked.length;
    if (shared && host.tree) return workspace(host.tree.repo)(op, path, ...rest);
    if (!runAt || at !== folder()) {
      at = folder();
      runAt = workspace(at);
    }
    return runAt(op, path, ...rest);
  };
  // The time a tool may work. A question to the user does not count.
  async function timed<T>(parent: AbortSignal, work: (signal: AbortSignal) => Promise<T>) {
    const limit = AbortSignal.timeout(deadline);
    try {
      return await work(AbortSignal.any([parent, limit]));
    } catch (error) {
      throw limit.aborted && !parent.aborted ? new Error(`The tool timed out after ${deadline / 1000} seconds`) : error;
    }
  }
  async function configured(signal: AbortSignal) {
    try {
      const config = JSON.parse(await run('read', '.mcp.json', signal));
      return z.strictObject({ command: z.literal('agentview-workspace') }).safeParse(config.mcpServers?.workspace)
        .success;
    } catch {
      return false;
    }
  }
  const definitions = new Map<string, z.ZodType>([
    ['Read', read],
    ['Grep', grep],
    ['Edit', edit],
    ['Bash', shell],
    ['Commit', commit],
    ['mcp__mekk__set_status', status],
    ...(host.task ? TASK_TOOLS : []).map((t): [string, z.ZodType] => [`${OWN}${t.name}`, z.strictObject(t.schema)]),
  ]);
  const schemas: ToolSchema[] = [];
  function expose(name: string, schema: z.ZodType) {
    schemas.push({ type: 'function', function: { name, parameters: z.toJSONSchema(schema, { io: 'input' }) } });
  }
  for (const [name, schema] of definitions) expose(name, schema);
  async function mcpRead(id: string, input: Record<string, string>, signal: AbortSignal) {
    if (!(await configured(signal))) return failed('MCP server unavailable');
    const response = (await mcpReply(
      { id, method: 'tools/call', params: { name: 'read', arguments: input } },
      [],
      async (_, args) => run('read', read.parse(args).file_path, signal),
    )) as { result: { content: { text: string }[]; isError?: boolean } };
    return { text: response.result.content[0].text, isError: Boolean(response.result.isError) };
  }
  async function approved(
    name: string,
    input: Record<string, string>,
    signal: AbortSignal,
    chatId: string,
    id: string,
  ) {
    const writing = name === 'Edit';
    const { permissionMode: mode } = host.state.session;
    const path = toolPath(name, input);

    if (!mode || !['auto', 'default', 'acceptEdits'].includes(mode)) return failed('Permission denied');
    const stamp = writing ? JSON.parse(await timed(signal, (limit) => run('snapshot', path, limit))) : null;
    signal.throwIfAborted();
    const decision = await host.ask(name, structuredClone(input), {
      signal,
      defaultToNo: true,
      suppressAlwaysAllowRule: true,
    });
    signal.throwIfAborted();
    if (decision.behavior === 'deny' && decision.note) return failed(decision.message);
    if (
      decision.behavior !== 'allow' ||
      JSON.stringify(decision.updatedInput) !== JSON.stringify(input) ||
      host.cwd !== cwd ||
      host.state.session.sessionId !== chatId ||
      host.state.session.permissionMode !== mode
    )
      return failed('Permission denied');
    return timed(signal, (limit) => perform(name, input, limit, id, path, stamp));
  }
  async function perform(
    name: string,
    input: Record<string, string>,
    signal: AbortSignal,
    id: string,
    path: string,
    stamp: unknown,
  ) {
    if (name === 'Edit')
      return success(
        await run('edit', path, signal, { stamp, old_string: input.old_string, new_string: input.new_string }),
      );
    if (name === 'Commit') return success(await gitCommit(folder(), input.message, signal));
    if (name === 'Bash') return success(await run(path ? 'lines' : 'pwd', path, signal));
    return mcpRead(id, input, signal);
  }
  async function dispatch(name: string, input: Record<string, string>, signal: AbortSignal, id: string) {
    const { sessionId: chatId } = host.state.session;
    if (!chatId || host.cwd !== cwd) return failed('Invalid session');
    if (name === 'mcp__mekk__set_status')
      return success(await statusTool.handler(status.parse(input), { host, cwd, chatId, provider: 'openrouter' }));
    const task = host.task && TASK_TOOLS.find((t) => name === `${OWN}${t.name}`);
    if (task) return success(await task.handler(input, { host, cwd, chatId, provider: 'openrouter' }));
    if (name === 'Read' || name === 'Grep')
      return success(
        await timed(signal, (limit) =>
          run(name === 'Grep' ? 'search' : 'read', input.file_path, limit, { pattern: input.pattern }),
        ),
      );
    return await approved(name, input, signal, chatId, id);
  }
  function problem({ name, arguments: text }: Call) {
    const schema = definitions.get(name);
    if (!schema) return `There is no tool ${name}. The tools are ${[...definitions.keys()].join(', ')}.`;
    let input: unknown;
    try {
      input = JSON.parse(text);
    } catch (error) {
      return `The arguments are not valid JSON: ${error instanceof Error ? error.message : error}`;
    }
    const parsed = schema.safeParse(input);
    return parsed.success ? null : `Wrong arguments for ${name}:\n${z.prettifyError(parsed.error)}`;
  }
  return {
    schemas,
    async prepare(signal) {
      if (await configured(signal)) {
        if (!definitions.has(mcpName)) {
          definitions.set(mcpName, read);
          expose(mcpName, read);
        }
      } else if (definitions.delete(mcpName)) schemas.pop();
    },
    problem,
    reads: (name) => name === 'Read' || name === 'Grep',
    edits: (name) => name === 'Edit',
    async run(call, signal) {
      const wrong = problem(call);
      if (wrong) return failed(wrong);
      try {
        // Without a time limit, since a big repo's worktree can take longer.
        if (WRITES.has(call.name) && !SPEC_EDIT.test(call.arguments)) await host.tree?.ensure();
        signal.throwIfAborted();
        return await dispatch(call.name, JSON.parse(call.arguments), signal, call.id);
      } catch (error) {
        return failed(signal.aborted ? 'Stopped' : error instanceof Error ? error.message : String(error));
      }
    },
  };
}
