import type { MorningChats } from '../hub/types';

// How the message of the morning and a card name a chat that waits.
type Asks = MorningChats['chats'][number]['ask'];

const HAS: Record<Asks, string> = { question: 'has a question', plan: 'has a plan', request: 'needs you' };

export const waitsHead = (title: string, ask: Asks) => `${title} ${HAS[ask]}`;
export const waitsText = (ask: Asks, text: string) => (ask === 'plan' ? 'Read it before it starts.' : text);
