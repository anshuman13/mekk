import { frame } from '../../http/stream.js';
import type { OwnRows } from './peers.js';

const PING_MS = 20_000;

// This Mac's own list for another Mac, sent whole at once and on each change.
export function ownStream(req: Request, follow: (tell: (own: OwnRows) => void) => () => void): Response {
  const bytes = new TextEncoder();
  let end: () => void = () => undefined;
  const body = new ReadableStream<Uint8Array>({
    start(out) {
      let open = true;
      const write = (data: string) => {
        if (!open) return;
        // One that takes nothing is gone. It asks again when it is back.
        if ((out.desiredSize ?? 0) < -20) return stop();
        out.enqueue(bytes.encode(data));
      };
      const stop = () => {
        end();
        out.close();
      };
      const ping = setInterval(() => write('event: ping\ndata:\n\n'), PING_MS);
      const leave = follow((own) => write(frame(JSON.stringify(own))));
      end = () => {
        if (!open) return;
        open = false;
        clearInterval(ping);
        leave();
      };
    },
    cancel: () => end(),
  });
  req.signal.addEventListener('abort', () => end());
  return new Response(body, { headers: { 'content-type': 'text/event-stream', 'cache-control': 'no-cache' } });
}
