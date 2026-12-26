import path from 'node:path';
import type { ChatRun } from '../../../../shared/protocol.js';
import { notifyRunEnded } from '../../integrations/notify.js';
import { desktopActive } from '../../presence.js';
import { STOPPED_BY_YOU } from '../../session/build/runs.js';
import { broadcastLive } from '../listing.js';
import { hub, live, viewers } from '../state.js';

// Of a build at its stop time: how it ended. What it asks counts as waiting from now on, and the list of that tells.
export function tellHeld(run: ChatRun, failed: boolean) {
  broadcastLive();
  const chat = live.get(run.chatId)?.chat;
  if (run.state !== 'done' || run.why === STOPPED_BY_YOU || (chat && viewers(chat))) return;
  notifyRunEnded(run, path.basename(chat?.cwd ?? run.cwd ?? ''), !desktopActive(hub.desktopAt), failed);
}
