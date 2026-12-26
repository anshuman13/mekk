import { describe, expect, it } from 'bun:test';
import { newBuild } from './engine.js';
import { featuresOf } from './features.js';
import { nightOf } from './night.js';
import { resultOf } from './result.js';
import type { EngineBuild } from './runner.js';
import { MIN, Play } from './testPlay.js';
import type { Build } from './types.js';

// What a build does when all is built before its stop time.

const HOUR = 60 * MIN;

class Night extends Play {
  constructor(more: Partial<Build> = {}) {
    super([]);
    this.b = newBuild(
      [1, 2].map((n) => ({ text: `Task ${n}`, files: [`${n}.ts`] })),
      1,
      undefined,
      [
        { id: 'move', name: 'Move a chat', tasks: [1] },
        { id: 'mute', name: 'Mute a chat', tasks: [2] },
      ],
    );
    Object.assign(this.b, { until: 8 * HOUR, more: 'Try the chats.', final: true, ...more });
    this.send({ kind: 'begin' });
  }

  get step() {
    return this.b.steps?.at(-1);
  }
  hand = (out: object) => this.send({ kind: 'step_done', ...this.live(this.step?.n), out });
  review = () => this.hand({});
  build(n: number) {
    this.finish(n);
    this.review();
  }
  // Both of your own features.
  own() {
    this.build(1);
    this.build(2);
    return this;
  }
  get saved() {
    return { id: 'b', title: 'Better chats', home: '/x', spec: 's.md', startedAt: 1, bases: {}, build: this.b };
  }
  lines = () => nightOf(this.saved as unknown as EngineBuild).map((l) => l.text);
  looks = () => this.b.steps?.filter((s) => s.kind === 'look').length ?? 0;
}

describe('when all is built before the stop time', () => {
  it('lets your task go on beside a search that asks for a permission, and starts no second one', () => {
    const p = new Night().own();
    const n = p.step?.n ?? 0;
    p.send({ kind: 'asking', ...p.live(n), what: 'Search the web' });
    p.send({ kind: 'time' });
    expect([p.step?.kind, p.looks()]).toEqual(['look', 1]);
    p.send({ kind: 'add_task', text: 'Task 3', files: [] });
    p.finish(3);
    p.review();
    p.send({ kind: 'time' }, 10 * HOUR);
    expect([p.b.status, p.task(3).step, p.looks()]).toEqual(['running', 'done', 1]);
    p.send({ kind: 'asking', ...p.live(n) });
    p.send({ kind: 'step_done', ...p.live(n), out: {} });
    expect(p.step?.kind).toBe('recap');
  });

  it('stops, unless you asked for more work', () => {
    const p = new Night({ more: undefined }).own();
    expect([p.step?.kind, p.looks()]).toEqual(['recap', 0]);
    p.hand({});
    expect(p.b.status).toBe('done');
    expect(p.lines()).toEqual([
      'Started with Move a chat',
      'Move a chat is built and reviewed',
      'Mute a chat is built and reviewed',
      'Nothing was left to build, so it stopped',
    ]);
  });

  it('works out one idea after another, builds none of them and lists them for you', () => {
    const p = new Night().own();
    p.hand({ idea: 'Put chats in folders' });
    p.hand({ idea: 'Show the day above old messages' });
    expect([p.b.features.length, p.b.tasks.length, p.step?.kind, p.looks()]).toEqual([2, 2, 'look', 3]);
    expect(p.lines().slice(3)).toEqual([
      'Started working out ideas',
      'Worked out an idea: Put chats in folders',
      'Worked out an idea: Show the day above old messages',
    ]);
    p.b.until = p.at;
    p.hand({});
    p.hand({});
    expect(p.b.status).toBe('done');
    const { left } = resultOf(p.saved as unknown as EngineBuild);
    expect(left.map((l) => l.title)).toEqual(['Put chats in folders', 'Show the day above old messages']);
  });

  it('looks on until the stop time, however often it finds nothing', () => {
    const p = new Night().own();
    for (let i = 0; i < 9; i++) p.hand({ tried: 'The chats' });
    expect([p.b.status, p.step?.kind, p.looks()]).toEqual(['running', 'look', 10]);
    p.b.until = p.at;
    p.hand({});
    expect([p.step?.kind, p.looks()]).toEqual(['recap', 10]);
  });

  it('starts no search at the stop time or at the weekly limit', () => {
    const p = new Night();
    p.build(1);
    p.finish(2);
    p.b.until = p.at;
    p.review();
    expect([p.step?.kind, p.looks()]).toEqual(['recap', 0]);
    const full = new Night();
    full.b.week = 95;
    full.finish(1);
    full.hand({});
    expect([full.b.status, full.looks(), full.lines().at(-1)]).toEqual([
      'done',
      0,
      'The weekly limit was reached, so it stopped',
    ]);
  });
});

describe('a search for more work', () => {
  it('starts while your own features wait for you, and your answer goes on beside it', () => {
    const p = new Night();
    const answers = [{ text: 'Yes', result: 'It does' }];
    p.send({ kind: 'task_blocked', ...p.live(1), needs: { text: 'Which?', answers } });
    p.build(2);
    expect([p.b.status, p.step?.kind]).toEqual(['running', 'look']);
    p.send({ kind: 'answer', task: 1, text: 'Yes' });
    expect([p.task(1).step, p.step?.step]).toEqual(['build', 'build']);
    expect(p.lines()).toEqual([
      'Started with Move a chat',
      'Move a chat has a question for you. Went on with Mute a chat',
      'Mute a chat is built and reviewed',
      'Started working out ideas',
    ]);
  });

  it('goes on while a feature that failed waits for you', () => {
    const p = new Night();
    p.send({ kind: 'task_blocked', ...p.live(1), needs: { text: 'It stopped twice' } });
    p.build(2);
    p.hand({});
    p.hand({});
    expect([p.b.status, p.looks()]).toEqual(['running', 3]);
    expect(p.lines()[1]).toBe('Move a chat could not be built. Went on with Mute a chat');
  });

  it('waits for the usage limit, a pause and a restart', () => {
    const p = new Night();
    p.build(1);
    p.finish(2);
    p.send({ kind: 'limit', until: p.at + HOUR });
    p.review();
    expect([p.b.status, p.looks()]).toEqual(['running', 0]);
    p.send({ kind: 'time' }, HOUR + 2 * MIN);
    expect(p.looks()).toBe(1);
    p.send({ kind: 'pause', afterTask: false });
    expect(p.b.status).toBe('paused');
    p.send({ kind: 'resume' });
    p.send({ kind: 'restart' });
    expect([p.looks(), p.step?.tries.length, p.last('resume')?.task]).toEqual([1, 1, p.step?.n]);
  });

  it('can be asked for and taken back while the build runs', () => {
    const p = new Night({ until: undefined, more: undefined });
    p.send({ kind: 'set', until: 8 * HOUR, more: 'Try it.' });
    p.own();
    expect(p.step?.kind).toBe('look');
    p.send({ kind: 'set', more: null });
    p.hand({});
    expect([p.step?.kind, p.b.until]).toEqual(['recap', 8 * HOUR]);
    expect(featuresOf(p.saved as unknown as EngineBuild)).toHaveLength(2);
  });
});
