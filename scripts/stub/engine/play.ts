// One build on the stub: the server's own engine, with the agents, merges and checks played instead of run. A script gives
// events a time in the past; what you press later gets the time of now.
import { createHash } from 'node:crypto';
import { cpSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import type { EngineBuild } from '../../../server/src/session/build/engine/runner';
import { newBuild, step } from '../../../server/src/session/build/engine/engine';
import { everyTask } from '../../../server/src/session/build/engine/draft';
import type {
  Adding,
  BuildEvent,
  Command,
  EngineFeature,
  Needs,
  StepOut,
} from '../../../server/src/session/build/engine/types';
import { isOver } from '../../../server/src/session/build/engine/view';
import { designOf, takePlanned } from '../../../server/src/session/build/engine/planning';
import { wholeOf } from '../../../server/src/session/build/engine/features';
import { featureSpec } from '../../../server/src/session/build/engine/whole';
import { builtDir, sentBackTask, versionPath } from '../../../shared/build/design';
import { featureTasks, tickNext, withOneTask } from '../../../shared/build/featureFile';
import { addTasks, finalCheck, markAside, tickTask } from '../../../shared/build/specTasks';
import { taskList } from '../../../shared/build/taskPart';
import { picturesOf } from './pages';
import { DID, FIXED, PLANNED, SKETCHES, type Said } from './refunds';
import { picturesDir } from '../../../server/src/sketch/pictures';

export const save = (file: string, text: string) => {
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, text);
};
const shortHash = (of: string) => Bun.hash(of).toString(16).padStart(7, '0').slice(0, 7);

type Sent = BuildEvent extends infer E ? (E extends BuildEvent ? Omit<E, 'at'> : never) : never;
const MIN = 60_000;
const FIXTURES = path.join(import.meta.dir, '../fixtures/refunds');
// How long the server's part of a task takes in a script.
const SECONDS: Partial<Record<Command['kind'], number>> = { merge: 4, check: 48, save: 1 };

type New = Pick<EngineBuild, 'id' | 'home' | 'spec' | 'chat' | 'title' | 'plan'> & {
  helpers: number;
  features?: EngineFeature[];
};

export class PlayedBuild {
  b: EngineBuild;
  // Your messages to each task's agent.
  readonly said: Record<number, { at: number; text: string }[]> = {};
  // The next check waits for you.
  stuck = false;
  // Told after each event of now, with the build from before it.
  changed: (before: EngineBuild) => void = () => undefined;
  // The time of a script, none once it is over.
  private clock?: number;
  private events: BuildEvent[] = [];
  private stepping = false;

  constructor(
    { features, helpers, ...o }: New,
    // What the agents of a build without features of their own said, by task.
    private did: Record<number, Said> = {},
    startedAt = Date.now(),
  ) {
    const text = readFileSync(path.join(o.home, o.spec), 'utf8');
    const list = taskList(text);
    const build = newBuild(list, helpers, finalCheck(text).command, features);
    this.b = {
      ...o,
      cwd: o.home,
      provider: 'claude',
      runtime: 'claude-sdk',
      bases: {},
      startedAt,
      build: { ...build, status: 'waiting', final: true },
    };
  }

  // Runs a script of events, each with the minutes before `now` it happened.
  script(now: number, play: (at: (ago: number) => void) => void) {
    play((ago) => {
      this.clock = Math.max(this.clock ?? 0, now - ago * MIN);
    });
    this.clock = undefined;
  }

  send(e: Sent) {
    this.events.push({ ...e, at: this.clock ?? Date.now() } as BuildEvent);
    if (this.stepping) return;
    this.stepping = true;
    const before = this.b;
    try {
      for (let next = this.events.shift(); next; next = this.events.shift()) this.take(next);
    } finally {
      this.stepping = false;
    }
    if (this.clock === undefined) this.changed(before);
  }

  private take(e: BuildEvent) {
    const { build, commands } = step(this.b.build, e);
    const b = { ...this.b, build };
    this.b = { ...b, endedAt: isOver(b) ? (this.b.endedAt ?? e.at) : undefined };
    for (const c of commands) this.obey(c);
  }

  private live(task: number) {
    return { task, try: everyTask(this.b.build).find((t) => t.n === task)?.tries.length ?? 0 };
  }

  private obey(c: Command) {
    if (this.clock !== undefined) this.clock += (SECONDS[c.kind] ?? 0) * 1000;
    switch (c.kind) {
      case 'start':
        this.b = { ...this.b, bases: { [c.task]: shortHash(this.b.id), ...this.b.bases } };
        this.send({ kind: 'agent_started', task: c.task, try: c.try, session: `${this.b.id}-s${c.task}-${c.try}` });
        return this.hear(c);
      case 'resume':
      case 'say':
        return this.hear(c);
      case 'stop':
        if (c.session) return;
        return this.send({ kind: 'agent_ended', task: c.task, try: c.try, reason: 'Stopped', passes: false });
      case 'merge':
        return this.send({ kind: 'merge_result', task: c.task, ok: true, detail: '' });
      case 'check':
        return this.check(c.task);
      case 'save':
        this.spec((text) => tickTask(text, c.task));
        return this.send({ kind: 'saved', task: c.task });
      case 'aside':
        return this.spec((text) => markAside(text, c.task, c.why));
      case 'add':
        return this.add(c);
    }
  }

  // The agent takes in what it is told.
  private hear(c: Extract<Command, { kind: 'start' | 'resume' | 'say' }>) {
    for (const { id, from, text } of c.say) {
      if (from === 'you') this.said[c.task] = [...(this.said[c.task] ?? []), { at: this.clock ?? Date.now(), text }];
      this.send({ kind: 'said', task: c.task, try: c.try, id });
    }
  }

  private check(task: number) {
    if (this.stuck) {
      this.stuck = false;
      const detail = 'src/shop.ts has changes of your own. Clear that up in /demo-shop, then answer here.';
      return this.send({ kind: 'check_result', task, ok: false, yours: true, detail });
    }
    this.send({ kind: 'check_result', task, ok: true, detail: 'Check passed in 48s' });
  }

  private spec(change: (text: string) => string) {
    const file = path.join(this.b.home, this.b.spec);
    writeFileSync(file, change(readFileSync(file, 'utf8')));
  }

  private unknown() {
    const list = taskList(readFileSync(path.join(this.b.home, this.b.spec), 'utf8'));
    return list.slice(this.b.build.tasks.length);
  }

  private textOf(a: Adding) {
    if ('text' in a) {
      const under = (a.under ?? []).flatMap((l) => l.split('\n')).filter((l) => l.trim());
      return [a.text, ...under.map((l) => `  ${l.trimEnd()}`)].join('\n');
    }
    const screen = this.b.build.screens?.find((x) => x.id === a.screen);
    if (!screen) throw new Error(`The build has no screen ${a.screen}`);
    return sentBackTask('', { ...a, slug: this.b.design ?? '', screen, version: screen.version });
  }

  // A screen that goes back becomes a task.
  private add({ items }: Extract<Command, { kind: 'add' }>) {
    const added = items.map((a) => {
      const [text = '', ...under] = this.textOf(a).split('\n');
      const files = a.files.length ? [`  Files: ${a.files.map((f) => `\`${f}\``).join(', ')}`] : [];
      this.spec((md) => addTasks(md, [[text, ...files, ...under].join('\n')]));
      return { id: a.id, text };
    });
    if (added.length) this.send({ kind: 'added', items: added, found: this.unknown() });
  }

  // A task you or the chat adds.
  addTask(text: string, files: string[] = []) {
    const line = text.replace(/\s+/g, ' ').trim();
    const under = files.length ? `\n  Files: ${files.map((f) => `\`${f}\``).join(', ')}` : '';
    this.spec((md) => addTasks(md, [`${line}${under}`]));
    for (const t of this.unknown()) this.send({ kind: 'add_task', ...t });
  }

  // The task or step an agent is at.
  private get at() {
    const t = everyTask(this.b.build).find((x) => x.step === 'build');
    if (!t) throw new Error('No agent works now');
    return t;
  }

  // The Planner hands in: what it decided, its sketches and the tasks go in the file of the feature.
  planned() {
    const { n, feature } = this.at;
    const f = this.b.build.features.find((x) => x.id === feature);
    const plan = PLANNED[f?.name ?? ''];
    const file = featureSpec(this.b, f);
    if (!plan || !file) throw new Error(`Nothing is planned for ${feature}`);
    const list = (title: string, lines: string[]) => ['', `## ${title}`, ...lines.map((l) => `- ${l}`)];
    const sketched = plan.screens.map((id) => `${SKETCHES[id].name} (desktop): ${this.sketch(id)}`);
    const parts = [...list('Decided', plan.decided), ...list('Sketches', sketched)];
    const isTask = (line: string) => !/^(### |After: )/.test(line);
    const tasks = ['', '## Tasks', ...plan.tasks.map((t) => (isTask(t) ? `- [ ] ${t}` : t))];
    save(file, `${[readFileSync(file, 'utf8').trim(), ...parts, ...tasks].join('\n')}\n`);
    const out = takePlanned(this.b, n);
    if (typeof out === 'string') throw new Error(out);
    this.b = { ...this.b, design: designOf(this.b) };
    this.send({ kind: 'step_done', ...this.live(n), out });
  }

  // As the check leaves it, without its pictures: the apps draw it themselves.
  private sketch(id: string) {
    const file = path.join(this.b.home, versionPath(designOf(this.b), id, 1));
    const text = JSON.stringify(SKETCHES[id].sketch, null, 2);
    save(file, text);
    save(path.join(picturesDir(file), 'of'), createHash('sha256').update(text).digest('hex'));
    return file;
  }

  // The Builder has finished the next `count` tasks of its feature, or a fix.
  built(count = 1) {
    for (let i = 0; i < count; i++) this.piece();
  }

  private piece() {
    const { n, fix, group } = this.at;
    const f = wholeOf(this.b.build, n);
    const file = f && featureSpec(this.b, f);
    if (!f || !file) return this.done(n, fix ? FIXED : this.did[n]);
    const text = tickNext(withOneTask(readFileSync(file, 'utf8'), f.name), group);
    save(file, text);
    const all = featureTasks(text, group);
    const did = all.filter((t) => t.done);
    const said = DID[did.at(-1)?.name ?? ''];
    const next = all.find((t) => !t.done)?.name;
    if (!next) return this.done(n, said, did.length);
    this.send({ kind: 'subtask_done', ...this.live(n), ...said, place: did.length, next });
  }

  private done(task: number, said?: Said, place?: number) {
    const commits = Array.from({ length: place ?? 1 }, (_, i) => shortHash(`task ${task} ${i}`));
    this.send({ kind: 'task_done', ...this.live(task), summary: '', ...said, commits, ...(place && { place }) });
  }
  // It asks something only you can decide.
  asks(needs: Needs) {
    this.send({ kind: 'task_blocked', ...this.live(this.at.n), needs });
    return this.b.build.tasks.find((t) => t.step === 'blocked')?.n ?? 0;
  }
  // The session of its agent is gone, so another one goes on.
  lost() {
    this.send({ kind: 'session_lost', ...this.live(this.at.n), reason: 'Its saved session is gone' });
  }
  // The review, a search at night or the recap hands in.
  ends(out: StepOut) {
    const { n, due, kind } = this.at;
    if (!kind) throw new Error('No review or recap runs');
    const screens = due?.map((id) => ({ id, pictures: this.pictures(id), differences: [] }));
    const commits = out.fixed?.length ? [shortHash(`step ${n}`)] : undefined;
    this.send({ kind: 'step_done', ...this.live(n), out, ...(screens && { screens }), ...(commits && { commits }) });
  }

  private pictures(screen: string) {
    const dir = path.join(this.b.home, builtDir(this.b.design ?? ''));
    mkdirSync(dir, { recursive: true });
    const all = picturesOf(screen);
    for (const { file } of all) cpSync(path.join(FIXTURES, file), path.join(dir, file));
    return all;
  }
}
