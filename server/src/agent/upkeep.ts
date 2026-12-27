import { startAutoArchive } from './claude/sessions/autoArchive.js';
import { scanSubChats } from './claude/sessions/subChatScan.js';

export { scanSubChats };

export function startChatUpkeep(
  busy: () => Set<string>,
  close: (sessionId: string) => Promise<void>,
  clean: () => void,
) {
  startAutoArchive(busy, close, clean);
  setTimeout(scanSubChats, 5_000).unref();
}
