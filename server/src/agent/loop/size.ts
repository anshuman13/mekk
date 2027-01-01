import type { Message } from './types.js';

const BYTES_PER_TOKEN = 4;

function bytesOf(m: Message) {
  if (m.role !== 'assistant') return Buffer.byteLength(JSON.stringify(m));
  const { usage: _, ...sent } = m;
  return Buffer.byteLength(JSON.stringify(sent));
}

export const tokensIn = (bytes: number) => Math.ceil(bytes / BYTES_PER_TOKEN);

// The tokens the next request sends: what the provider last counted, and a quarter of the bytes that are new since.
// extra: the bytes of the instructions and the tools, for a chat without a count.
export function sizeOf(messages: readonly Message[], extra = 0) {
  let bytes = 0;
  for (let i = messages.length - 1; i >= 0; i--) {
    const m = messages[i];
    if (m.role === 'assistant' && m.usage) return m.usage.input + m.usage.output + tokensIn(bytes);
    bytes += bytesOf(m);
  }
  return tokensIn(bytes + extra);
}
