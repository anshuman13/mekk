import { isProfile } from '../core/db.js';
import { LookFailed, NoNotes, NotFound, Stopped, isKind, stopLook, syncTranscript } from '../meetings/looks.js';
import { searchTranscripts, transcriptText } from '../meetings/transcripts.js';
import { errText } from '../../../shared/util.js';
import { body, send, type Routes } from './http.js';

type Asked = { profile?: unknown; id?: unknown; instructions?: unknown; format?: unknown; notes?: unknown };

const statusOf = (err: unknown) => (err instanceof NotFound ? 404 : err instanceof NoNotes ? 400 : 502);

export const transcriptRoutes: Routes = {
  // Answers when the look is over. A look that failed answers why, in the words of the page.
  'POST /transcripts': async (c) => {
    const data = await body<Asked>(c, 10_000);
    if (!data) return;
    const { profile, id, instructions, format } = data;
    if (!isProfile(profile) || typeof id !== 'string') {
      send(c.res, 400, { error: 'Missing profile or id' });
      return;
    }
    if (format !== undefined && !isKind(format)) {
      send(c.res, 400, { error: 'No such kind of summary' });
      return;
    }
    try {
      const wish = {
        format,
        notes: data.notes === true,
        instructions: typeof instructions === 'string' ? instructions : '',
      };
      send(c.res, 200, { saved: await syncTranscript(c.getDb(), profile, id, wish) });
    } catch (err) {
      if (err instanceof Stopped) send(c.res, 200, { saved: 0, stopped: true });
      else send(c.res, statusOf(err), { error: errText(err), ...(err instanceof LookFailed && { why: errText(err) }) });
    }
  },

  'POST /transcripts/stop': async (c) => {
    const data = await body<Asked>(c, 10_000);
    if (!data) return;
    if (!isProfile(data.profile) || typeof data.id !== 'string') {
      send(c.res, 400, { error: 'Missing profile or id' });
      return;
    }
    send(c.res, 200, { stopped: stopLook(data.profile, data.id) });
  },

  'GET /transcripts/search': ({ res, url, getDb }) => {
    const profile = url.searchParams.get('profile');
    const at = (name: string) => Number(url.searchParams.get(name)) || undefined;
    send(res, 200, {
      hits: searchTranscripts(
        getDb(),
        url.searchParams.get('q') ?? '',
        isProfile(profile) ? profile : undefined,
        undefined,
        { from: at('from'), to: at('to') },
      ),
    });
  },

  'GET /transcript': ({ res, url, getDb }) => {
    const profile = url.searchParams.get('profile');
    const text = isProfile(profile) ? transcriptText(getDb(), profile, url.searchParams.get('id') ?? '') : null;
    send(res, text == null ? 404 : 200, text == null ? { error: 'No transcript' } : { text });
  },
};
