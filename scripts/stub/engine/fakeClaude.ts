// The scripted Claude of a whole build (../engineRun.ts), preloaded in the server and in its agent host in place of the
// SDK's `query`. It works through the tools its session really has, and keeps a transcript as Claude does, so a new host
// finds its sessions again. Every message it gets is a line in agents.jsonl.
import { createHash, randomUUID } from 'node:crypto';
import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import type { SDKUserMessage } from '@anthropic-ai/claude-agent-sdk';
import { Client } from '@modelcontextprotocol/sdk/client/index.js';
import { InMemoryTransport } from '@modelcontextprotocol/sdk/inMemory.js';
import type { McpServer } from '@modelcontextprotocol/sdk/server/mcp.js';
import { versionPath } from '../../../shared/build/design';
import { featureTasks, tickNext } from '../../../shared/build/featureFile';
import { picturesDir } from '../../../server/src/sketch/pictures';
import { asQuery, ScriptedClaude } from '../claude';

export const RUN_HOME = 'MEKK_ENGINE_RUN';
export const LOG = 'agents.jsonl';
export type Told = { at: number; pid: number; session: string; cwd: string; text: string; trouble?: string };

// Its features, by the id of their task on the Board. The Builder of the first asks something, and still works when the server
// ends.
export const CARDS = { button: 'card-button', form: 'card-form', email: 'card-email' };
export const CHANGE = 'They can ask for 14 days.';
export const BUG = 'send.ts:4 pays twice when Send is pressed twice';
export const IDEA = 'Add a photo to a refund';
export const CHECK = 'test -n "$(ls src)" && ! grep -r BROKEN src';

export const CARD_TEXT =
  'A paid order gets a button that asks for a refund.\n\n- It is gone after 30 days.\n- The last day stands beside it.\n- An unpaid order has none.\n- Checkout stays as it is.\n- One that was refunded says so.';
const POLISH = 'src/polish.ts';
const PNG = Buffer.from('\x89PNG\r\n\x1a\n', 'latin1');
const THINK_MS = 40;

type Options = { cwd: string; resume?: string; mcpServers?: { mekk?: { instance?: McpServer } } };

class FakeClaude extends ScriptedClaude {
  private client?: Promise<Client>;
  private let: () => void = () => undefined;

  constructor(
    private home: string,
    private options: Options,
  ) {
    super(options.cwd, options.resume ?? randomUUID(), THINK_MS);
  }

  private get transcript() {
    const dir = path.join(this.home, '.claude/projects', this.cwd.replace(/[^a-zA-Z0-9]/g, '-'));
    mkdirSync(dir, { recursive: true });
    return path.join(dir, `${this.session}.jsonl`);
  }

  private keep(type: 'user' | 'assistant', message: unknown) {
    const { cwd, session: sessionId } = this;
    const old = existsSync(this.transcript) ? readFileSync(this.transcript, 'utf8').trim().split('\n') : [];
    const parentUuid = old.length ? JSON.parse(old[old.length - 1]).uuid : null;
    const at = { uuid: randomUUID(), parentUuid, timestamp: new Date().toISOString(), isSidechain: false };
    appendFileSync(this.transcript, `${JSON.stringify({ type, message, ...at, cwd, sessionId })}\n`);
  }

  protected override emit(msg: Record<string, unknown>) {
    if (msg.type === 'user' || msg.type === 'assistant') this.keep(msg.type, msg.message);
    super.emit(msg);
  }

  // What a resumed session still knows: the first message it got.
  private get first() {
    const lines = existsSync(this.transcript) ? readFileSync(this.transcript, 'utf8').trim().split('\n') : [];
    const told = lines
      .map((l) => JSON.parse(l))
      .find((l) => l.type === 'user' && typeof l.message.content === 'string');
    return told?.message.content as string | undefined;
  }

  private told(text: string, trouble?: string) {
    const line: Told = { at: Date.now(), pid: process.pid, session: this.session, cwd: this.cwd, text, trouble };
    appendFileSync(path.join(this.home, LOG), `${JSON.stringify(line)}\n`);
  }

  protected override async answer(text: string) {
    this.told(text);
    const first = this.first ?? text;
    this.keep('user', { role: 'user', content: text });
    try {
      const names = await this.tools();
      if (names.includes('task_done')) return await this.build(text, first);
      if (names.includes('plan_done')) return await this.plan(text);
      if (names.includes('review_done')) return await this.review(text);
      if (names.includes('recap_done')) return await this.recap(text);
      return await this.chat(text);
    } catch (err) {
      this.told(text, String(err));
      return `Failed: ${err}`;
    }
  }

  private connect() {
    this.client ??= (async () => {
      const [mine, theirs] = InMemoryTransport.createLinkedPair();
      const client = new Client({ name: 'fake-claude', version: '1' });
      await this.options.mcpServers?.mekk?.instance?.connect(theirs);
      await client.connect(mine);
      return client;
    })();
    return this.client;
  }

  private async tools() {
    if (!this.options.mcpServers?.mekk?.instance) return [];
    return (await (await this.connect()).listTools()).tools.map((t) => t.name);
  }

  // A call with its result, as the session shows them. The tool has to answer what the fake counts on.
  private async use(name: string, args: Record<string, unknown>, wants: string) {
    const id = randomUUID();
    this.say({ type: 'tool_use', id, name: `mcp__mekk__${name}`, input: args });
    const got = await (await this.connect()).callTool({ name, arguments: args });
    const [{ text }] = got.content as { text: string }[];
    const result = { type: 'tool_result', tool_use_id: id, content: text, is_error: Boolean(got.isError) };
    this.emit({ type: 'user', message: { role: 'user', content: [result] } });
    if (!text.includes(wants)) throw new Error(`${name} answered: ${text}`);
  }

  // Works on until it is stopped, or its host ends.
  private works() {
    return new Promise<string>((ok) => {
      this.let = () => ok('');
    });
  }

  override async interrupt() {
    await super.interrupt();
    this.let();
  }

  private write(rel: string, data: string | Buffer) {
    const file = path.resolve(this.cwd, rel);
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, data);
    return file;
  }

  private async chat(text: string) {
    if (!text.startsWith('Work this out with me') && !text.includes(CHANGE)) return 'Fine.';
    if (text.includes(CHANGE)) {
      const text = `${CARD_TEXT}\n- ${CHANGE}`;
      await this.use('board', { do: 'change', id: CARDS.button, text }, 'Changed.');
    }
    await this.use('build', { do: 'plan', tasks: Object.values(CARDS), check: CHECK }, 'Planned: 3 features');
    return 'It builds refunds.';
  }

  // The Planner: two tasks for each feature, and a sketch for the one with a page.
  private async plan(text: string) {
    const file = /Then write (\S+):$/m.exec(text)?.[1] ?? '';
    const parts = [
      readFileSync(file, 'utf8').trim(),
      '',
      '## Tasks',
      '- [ ] The page. `page.ts`',
      '- [ ] Send it. `send.ts`',
    ];
    if (text.includes('Refund button')) {
      const [, dir] = /^- .+ \(desktop\): (\S+)\/[^/]+$/m.exec(text) ?? [];
      const sketch = path.join(dir, path.basename(versionPath('x', 'order', 1)));
      const drawn = JSON.stringify({ app: 'desktop', page: [{ button: { label: 'Ask refund', look: 'primary' } }] });
      this.write(sketch, drawn);
      this.write(path.join(picturesDir(sketch), 'of'), createHash('sha256').update(drawn).digest('hex'));
      parts.splice(1, 0, '', '## Sketches', `- Order page (desktop): ${sketch}`);
    }
    this.write(file, `${parts.join('\n')}\n`);
    await this.use('plan_done', {}, 'Recorded');
    return 'Designed.';
  }

  // The Builder of a feature: it does one task of its file after the other, and Mekk commits each.
  private async build(text: string, brief: string) {
    const file = /^Build the feature in (\S+?)\. /.exec(brief)?.[1];
    if (!file) throw new Error('This brief names no feature');
    const name = path.basename(file, '.md');
    const asks = name.includes('button');
    if (text === brief && asks) {
      this.write(`src/${name}-1.ts`, 'half a line');
      const answers = [
        { answer: '14 days', result: 'Fewer refunds' },
        { answer: '30 days', result: 'As the terms say' },
      ];
      await this.use('task_blocked', { question: 'How late can they ask?', answers }, 'question');
      return 'I asked.';
    }
    if (text.startsWith('Message from the user')) return this.works();
    const tasks = readFileSync(file, 'utf8');
    const place = featureTasks(tasks).filter((t) => t.done).length + 1;
    if (text.includes('Now do') || place === 1) {
      const src = `src/${name}-${place}.ts`;
      // Cut off, its own files are still there.
      if (asks && place === 1 && !existsSync(path.join(this.cwd, src))) throw new Error(`${src} is gone`);
      this.write(src, `export const by = '${this.session}';\n`);
      this.write(file, tickNext(tasks));
    } else if (!text.includes('compared'))
      this.write(`src/${name}-fix-${Date.now()}.ts`, 'export const fixed = true;\n');
    await this.use('task_done', { summary: `Built task ${place}.`, works: `Task ${place} works` }, 'Mekk checks');
    return 'Done.';
  }

  private pictures(base: string, states: string[]) {
    return states.flatMap((state) =>
      ['light', 'dark'].map((theme) => ({ state, theme, file: this.write(`${base}-${state}-${theme}.png`, PNG) })),
    );
  }

  // The review of the page fixes something small itself and sends a bug back. The ones after it find nothing.
  private async review(text: string) {
    const dir = /^Save the pictures as PNG files in (\S+), named/m.exec(text)?.[1];
    const screens = [...text.matchAll(/^- .+ \(id ([\w-]+), .+?\): .*States: ("[^"]+"(?:, "[^"]+")*)/gm)].map(
      ([, id, states]) => ({
        id,
        pictures: this.pictures(
          `${dir}/${id}`,
          [...states.matchAll(/"([^"]+)"/g)].map((m) => m[1]),
        ),
      }),
    );
    const first =
      Boolean(dir) && text.startsWith('Review the finished feature') && !existsSync(path.join(this.cwd, POLISH));
    if (first) this.write(POLISH, 'export const spacing = 8;\n');
    const report = {
      fixed: first ? ['The button stood too close to the items.'] : [],
      bugs: first ? [{ text: BUG }] : [],
      board: first ? [{ title: IDEA, text: 'Customers want to show what is broken.' }] : [],
      undecided: [],
      screens,
    };
    await this.use('review_done', report, 'Mekk checks');
    return 'Reviewed.';
  }

  private async recap(text: string) {
    const parts = [...text.matchAll(/^- ([\w-]+), .+: \d+ of \d+ tasks done/gm)].map(([, id]) => ({
      id,
      now: `The ${id} works.`,
    }));
    await this.use('recap_done', { parts, left: [], unchecked: ['A real card'] }, 'Recorded');
    return 'Told.';
  }
}

async function* nobody() {
  // A question without a chat, such as one for a title.
}

const home = process.env[RUN_HOME];
if (home) {
  if (os.homedir() !== home || !path.basename(home).startsWith('mekk-run-'))
    throw new Error(`${os.homedir()} is no home for a test`);
  const sdk = '@anthropic-ai/claude-agent-sdk';
  const real = await import(Bun.resolveSync(sdk, path.join(import.meta.dir, '../../../server/src')));
  const query = ({ prompt, options }: { prompt: string | AsyncIterable<SDKUserMessage>; options: Options }) => {
    const claude = new FakeClaude(home, options);
    if (typeof prompt === 'string') setTimeout(() => claude.close(), THINK_MS);
    return asQuery(claude, typeof prompt === 'string' ? nobody() : prompt);
  };
  Bun.plugin({
    name: 'fake-claude',
    setup: (b) => {
      b.module(sdk, () => ({ exports: { ...real, query }, loader: 'object' }));
    },
  });
}
