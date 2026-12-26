import path from 'node:path';
import { z } from 'zod';
import { isSpecPath } from '../../../../shared/build/specTasks.js';
import { errText } from '../../../../shared/util.js';
import { BUILD_GUIDE } from '../../guides/guides.js';
import { defineTool } from './tool.js';

export const BUILD_RULES = [
  'When the user asks to build something task by task, overnight or until a time, start it with mcp__mekk__start_build instead of telling them to type /build.',
  'It opens a new chat in the project, linked under this chat and shown here as a build card with its state and progress, that draws a design first when a page or layout changes, writes a spec and builds its tasks one by one, each in a fresh context, committing without pushing. Without auto it waits for the user to approve the spec and stops on a blocked task; with until it starts nothing new after that time, and with find_more it looks for more work when all is built before then. A build uses at most 1 helper agent per task unless the user sets a number: pass helpers when they name one, and for a running build tell them to send /build helpers N in the build chat.',
  'A build that adds a page or changes a layout first waits in its own chat with a choice and then with a design to look at; tell the user to open it there.',
  'When the user says a waiting build looks good or to go ahead, approve it with mcp__mekk__approve_build instead of messaging the build chat or telling the user to tap Approve. In the design step that approves the newest version of every screen, so call it only when the user has seen the design. At the end such a build waits until the user has looked at each built screen beside its design; approving accepts them all.',
].join(' ');

// For a chat whose builds run on the engine.
export const ENGINE_BUILD_RULES = `When the user asks to build something or to work out an idea, read ${BUILD_GUIDE} first.`;

const NONE = 'This chat cannot run builds.';
const until = z
  .string()
  .regex(/^\d{1,2}:\d{2}$/)
  .optional()
  .describe('Start nothing new after this local time, HH:MM.');

export const engineBuildTool = defineTool({
  name: 'build',
  description: `Plan, read or steer a build of this chat. Read ${BUILD_GUIDE} before you plan one.`,
  schema: {
    do: z
      .enum(['plan', 'add', 'state', 'message', 'pause', 'resume', 'stop'])
      .describe(
        'plan: the tasks to build, in order. The user starts it with Build all. add: one more task from Backlog, at the end. state: what runs, what comes next and what waits for the user. message: pass on what the user said, in their words. stop: ends the build for good, only when the user asks.',
      ),
    tasks: z.array(z.string()).optional().describe('For plan and add: ids of tasks in Backlog.'),
    check: z.string().optional().describe("For plan: the one command that runs this project's check."),
    until,
    text: z.string().optional().describe('For message.'),
  },
  async handler({ do: what, tasks = [], check, until, text = '' }, { host, unattended }) {
    const { builds } = host;
    if (unattended || !builds) return NONE;
    if ((what === 'plan' || what === 'add') && !tasks.length) return 'Give the ids of the tasks.';
    if (what === 'message' && !text.trim()) return 'Give the text of the message.';
    try {
      if (what === 'plan') return await builds.plan(tasks, { check, until });
      if (what === 'add') return await builds.add(tasks);
      if (what === 'state') return await builds.state();
      if (what === 'message') return await builds.message(text.trim());
      return await builds.act(what);
    } catch (err) {
      return `Not done: ${errText(err)}`;
    }
  },
});

export const buildTool = defineTool({
  name: 'start_build',
  description:
    'Start a build run in a new chat in a project: a spec, then its tasks one by one, each in a fresh context. The build chat is linked under this chat, which shows it as a build card. The same as typing /build there.',
  schema: {
    request: z.string().optional().describe('What to build, as the user said it. Omit when spec is given.'),
    spec: z
      .string()
      .optional()
      .describe('An existing spec to build, .mekk/specs/<slug>.md, relative to folder or absolute.'),
    folder: z.string().optional().describe("Absolute path of the project. Defaults to this chat's folder."),
    auto: z
      .boolean()
      .optional()
      .describe('true only when the user asked for no approval: skip blocked tasks instead of waiting.'),
    until,
    find_more: z
      .boolean()
      .optional()
      .describe('true only when the user asked for it: with until, look for more work when all is built before then.'),
    helpers: z
      .number()
      .int()
      .min(0)
      .optional()
      .describe('Helper agents each task may use. Only when the user gave a number; without it a task uses at most 1.'),
  },
  async handler({ request, spec, folder, auto, until, find_more, helpers }, { cwd, chatId, host, unattended }) {
    // A build chat is not sandboxed, so a job may not open one.
    if (unattended) return 'An unattended chat cannot start builds.';
    if (!host.startBuild) return 'This chat cannot start builds.';
    const dir = path.resolve(folder ?? cwd);
    const rel = spec ? path.relative(dir, path.resolve(dir, spec)) : '';
    if (spec && !isSpecPath(rel)) return `No spec at ${spec} in ${dir}.`;
    const what = rel || request?.replace(/\s+/g, ' ').trim();
    if (!what) return 'Give a request or a spec.';
    const count = helpers === undefined ? '' : `helpers ${helpers}`;
    const line = ['/build', auto && 'auto', until && `until ${until}${find_more ? ' find more work' : ''}`, count, what]
      .filter(Boolean)
      .join(' ');
    try {
      return `Build started in a new chat (${await host.startBuild(dir, line, chatId)}): ${line}`;
    } catch (err) {
      return `Build not started: ${errText(err)}`;
    }
  },
});

export const approveBuildTool = defineTool({
  name: 'approve_build',
  description:
    'Approve the spec of a build this chat started, or resume one that is paused or blocked, as Build all or Resume on its build card does. A build in its design step gets the newest version of every screen approved; one that waits for how to start takes the picked path, and one that shows its built screens gets all of them accepted. Without chat it approves every waiting build this chat started.',
  schema: {
    chat: z.string().optional().describe('The build chat id from the start_build result, to approve only that build.'),
  },
  async handler({ chat }, { chatId, host }) {
    if (!host.approveBuild || !chatId) return 'This chat cannot approve builds.';
    return host.approveBuild(chatId, chat);
  },
});
