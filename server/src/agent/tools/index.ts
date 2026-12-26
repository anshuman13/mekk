import { z } from 'zod';
import { approveBuildTool, BUILD_RULES, buildTool, ENGINE_BUILD_RULES, engineBuildTool } from './build.js';
import { chatSearchTool } from './chats.js';
import { boardTool, DATA_RULES, jobsTool, meetingsTool, tasksTool } from './data.js';
import { FINANCE_RULES, financeTool } from './finance.js';
import { findingsTool } from './findings.js';
import { LOOK_AT_PAGE_RULES, lookAtPageTool } from './lookAtPage.js';
import { OPEN_FILE_RULES, openFileTool } from './openFile.js';
import { PHONE_ALARM_RULES, phoneAlarmTool } from './phoneAlarm.js';
import { runCodeTool } from './runCode.js';
import { REPLY_RULES, STATUS_RULES, WRITING_RULES, statusTool } from './status.js';
import type { TaskLink } from '../types.js';
import { TASK_TOOLS, taskTools } from './task.js';
import type { Tool, ToolCtx } from './tool.js';
import { TRAVEL_RULES, travelTool } from './travel.js';
import { WIKI_RULES, wikiPageTool, wikiProposeTool, wikiRetireTool, wikiSearchTool } from './wiki.js';

// The tools every provider's chats get, as mcp__mekk__<name>.
export const TOOLS: Tool[] = [
  statusTool,
  openFileTool,
  lookAtPageTool,
  wikiSearchTool,
  wikiPageTool,
  wikiProposeTool,
  wikiRetireTool,
  chatSearchTool,
  boardTool,
  tasksTool,
  meetingsTool,
  jobsTool,
  findingsTool,
  buildTool,
  approveBuildTool,
  runCodeTool,
  travelTool,
  financeTool,
  phoneAlarmTool,
];

// Only the session of a build's task can end that task. In Claude it says by its kind which tools it gets. plans: a chat that can have a build on the engine.
export const toolsFor = (task: boolean | TaskLink['kind'], plans = false): Tool[] => [
  ...new Set([
    ...(plans ? TOOLS.filter((t) => t !== buildTool && t !== approveBuildTool) : TOOLS),
    ...(typeof task === 'string' ? taskTools(task) : task ? TASK_TOOLS : []),
    ...(plans ? [engineBuildTool as Tool] : []),
  ]),
];

// Tools that go through the chat's permission mode like Bash, since they run code.
export const ASK_TOOLS = ['run_code'];

// The chat runs in Mekk, so advice for the claude terminal does not apply.
const HOST_RULES =
  "This chat runs on this Mac inside Mekk, the user's own IDE-like app for desktop and Android; it is not a terminal and the user cannot see this Mac's screen. Mekk shows the chat beside an editor with diffs, an Explorer, Source Control and a terminal. The editor follows the files you change, and a file path in inline code in your reply opens there when clicked. Never tell the user to run claude --continue, start a new terminal session or restart Claude Code. An MCP server or connector that connects after this chat started loads only when Mekk restarts its server (Developer: Restart Server When Agents Are Idle). Say that in one line and carry on with the rest of the work.";

export const toolInstructions = (plans: boolean) =>
  [
    HOST_RULES,
    OPEN_FILE_RULES,
    LOOK_AT_PAGE_RULES,
    STATUS_RULES,
    REPLY_RULES,
    WRITING_RULES,
    WIKI_RULES,
    DATA_RULES,
    plans ? ENGINE_BUILD_RULES : BUILD_RULES,
    TRAVEL_RULES,
    FINANCE_RULES,
    PHONE_ALARM_RULES,
  ].join(' ');
export const TOOL_INSTRUCTIONS = toolInstructions(false);

export async function callTool(name: string, args: unknown, ctx: ToolCtx, tools = TOOLS): Promise<string> {
  const tool = tools.find((t) => t.name === name);
  if (!tool) throw new Error(`No tool ${name}`);
  return tool.handler(z.object(tool.schema).parse(args), ctx);
}
