import type { Undone } from '../../../../shared/protocol.js';
import { undone } from '../../workspace/kept/undone.js';
import type { KeptCopyAsk } from '../protocol.js';
import { live } from '../state.js';

// Writes the copy of a chat for Kept copies. An open chat with the card of these changes does it in its own turn, and its
// card then says what came back; a closed one learns it when it opens.
export function keptCopy(req: KeptCopyAsk): Promise<{ undone?: Undone; changed?: string[] }> {
  const { owner, copy } = req;
  const run = async () => {
    if (req.act === 'back') return undone.bring(owner, copy, req.into, req.paths, req.over, req.title);
    undone.drop(owner, copy);
    return {};
  };
  const chat = [...live.values()].map((l) => l.chat).find((c) => c.review.has(copy));
  return chat ? chat.review.inTurn(copy, run) : run();
}
