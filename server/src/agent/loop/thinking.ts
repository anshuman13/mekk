import { randomUUID } from 'node:crypto';
import type { LiveHost } from '../liveText.js';
import { thinkingEvent } from '../steps.js';

export function showThinking(chat: LiveHost) {
  let text = '';
  let shown = false;

  function show() {
    if (shown) return;
    const event = thinkingEvent(randomUUID(), { thinking: text }, Date.now());
    if (!event) return;
    shown = true;
    chat.pushEvent(event);
  }

  function add(more: string) {
    if (shown) return;
    text = (text + more).trimStart();
    if (text.includes('\n')) show();
  }

  function drop() {
    text = '';
  }

  return { add, show, drop };
}
