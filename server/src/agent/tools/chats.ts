import path from 'node:path';
import { z } from 'zod';
import { errText } from '../../../../shared/util.js';
import { defineTool } from './tool.js';

export const chatSearchTool = defineTool({
  name: 'chat_search',
  description:
    'Search only past chats (Claude, Codex and OpenRouter) of this profile (not the wiki), ranked by keywords: chats holding more of the words come first. Returns title, folder, date, session id and a snippet.',
  schema: { query: z.string() },
  // Loaded on the call: search reaches the provider registry, which would make the tool list import the drivers that import it.
  handler: async ({ query }, { cwd, chatId }) => {
    const { searchChats } = await import('../allChats.js');
    return searchChats(query, cwd, chatId);
  },
});

export const newChatTool = defineTool({
  name: 'new_chat',
  description:
    'Open a new chat in a project and send it its first message, which it starts to work on at once. This chat goes on and does not get its answer. Use it only when the user asks for a new chat, also when they call it a session. The new chat knows nothing of this one, so the message has all it needs: what the user wants, what is known and which files or links it is about.',
  schema: {
    text: z.string().describe('The first message, as the user would write it.'),
    folder: z
      .string()
      .optional()
      .describe("Absolute path of the project the chat is about. Defaults to this chat's folder."),
  },
  async handler({ text, folder }, { cwd, host, unattended }) {
    // A new chat is not sandboxed, so a job may not open one.
    if (unattended || !host.newChat) return 'This chat cannot open a new chat.';
    if (!text.trim()) return 'Give the first message.';
    const dir = path.resolve(folder ?? cwd);
    try {
      return `Opened a new chat (${await host.newChat(dir, text.trim())}) in ${dir}. It has the message.`;
    } catch (err) {
      return `No chat opened: ${errText(err)}`;
    }
  },
});
