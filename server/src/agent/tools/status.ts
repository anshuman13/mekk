import { z } from 'zod';
import { defineTool } from './tool.js';

// The one rule for the final reply, the same text for every provider. Subagents and lean build tasks have their own.
export const REPLY_RULES =
  'Start a reply with the outcome or the answer, in one plain sentence. Stay under 80 words unless the user asks for detail.';

// How every text reads, the same for every provider, their helpers and build tasks. It is sent with every chat, so keep it short.
export const WRITING_RULES =
  'Write short, plain English in everything people read. No "not X, but Y", punchlines or stock AI words, and never invent facts. When you edit, keep the author\'s voice.';

export const statusTool = defineTool({
  name: 'set_status',
  description:
    'Update the one-line status the user follows your work by, often on a phone. Call it when you begin a task, move to a new step or change your plan, and when you finish. Write it in the words the user would use, without code names.',
  schema: {
    text: z.string().max(200),
    done: z
      .string()
      .max(160)
      .optional()
      .describe(
        'The task you just finished, as one plain sentence saying what changed, such as "Merged Plan first and Spec flow into one Build row". Name the change, never the process, such as "Ran the checks". Omit when nothing new is done.',
      ),
    next: z.array(z.string().max(120)).max(12).optional().describe('Remaining tasks, in order. Empty when done.'),
    agent: z.string().optional().describe('Set by Mekk for calls from a subagent. Never pass it yourself.'),
  },
  async handler({ text, done, next, agent }, { host }) {
    // A subagent's steps show in its own transcript; the chat's status line stays the main agent's.
    if (agent) return 'ok';
    host.setStatus(text, { done, next });
    return 'ok';
  },
});
