import { randomUUID } from 'node:crypto';
import { type LiveHost, LiveText } from '../liveText.js';

export function showReplies(chat: LiveHost) {
  const live = new LiveText(chat);
  let eventId = randomUUID();
  let earlierParts = '';
  let lastReply = '';

  function remember(text: string) {
    if (text.trim()) lastReply = earlierParts + text;
  }

  return {
    remember,
    last: () => lastReply,
    add: (more: string) => live.delta(eventId, more),
    restart: () => live.restart(eventId, earlierParts),
    keepOpen(text: string) {
      remember(text);
      earlierParts += text;
    },
    finish(text: string) {
      remember(text);
      live.finish(eventId, earlierParts + text);
      eventId = randomUUID();
      earlierParts = '';
    },
    end: () => live.end(),
  };
}
