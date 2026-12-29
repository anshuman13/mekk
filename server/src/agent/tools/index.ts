import { z } from 'zod';
import { approveBuildTool, buildTool, engineBuildTool } from './build.js';
import { chatSearchTool, newChatTool } from './chats.js';
import { boardTool, jobsTool, meetingsTool, tasksTool } from './data.js';
import { explainCodeTool } from './explainCode.js';
import { financeTool } from './finance.js';
import { findingsTool } from './findings.js';
import { lookAtPageTool } from './lookAtPage.js';
import { openFileTool } from './openFile.js';
import { phoneAlarmTool } from './phoneAlarm.js';
import { runCodeTool } from './runCode.js';
import { REPLY_RULES, WRITING_RULES, statusTool } from './status.js';
import type { TaskLink } from '../types.js';
import { TASK_TOOLS, taskTools } from './task.js';
import type { Tool, ToolCtx } from './tool.js';
import { travelTool } from './travel.js';
import { wikiPageTool, wikiProposeTool, wikiRetireTool, wikiSearchTool } from './wiki.js';

// The tools every provider's chats get, as mcp__mekk__<name>.
export const TOOLS: Tool[] = [
  statusTool,
  openFileTool,
  explainCodeTool,
  lookAtPageTool,
  wikiSearchTool,
  wikiPageTool,
  wikiProposeTool,
  wikiRetireTool,
  chatSearchTool,
  newChatTool,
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

// Tools that go through the chat's permission mode like Bash, since they run code or start a chat with a mode of its own.
export const ASK_TOOLS = ['run_code', 'new_chat'];

// Sent with every chat, so only what no tool can say for itself: the rules of a tool stand in its description.
const MEKK_RULES =
  "You run inside Mekk, the user's own app, and they cannot see this Mac's screen: show a file with mcp__mekk__open_file, and explain code in the file itself with mcp__mekk__explain_code. For the user's tasks, Board, meetings, jobs, wiki, trips, finances and phone alarms, and to build something or work out an idea, use the mekk tools.";

export const TOOL_INSTRUCTIONS = [MEKK_RULES, REPLY_RULES, WRITING_RULES].join(' ');

export async function callTool(name: string, args: unknown, ctx: ToolCtx, tools = TOOLS): Promise<string> {
  const tool = tools.find((t) => t.name === name);
  if (!tool) throw new Error(`No tool ${name}`);
  return tool.handler(z.object(tool.schema).parse(args), ctx);
}
