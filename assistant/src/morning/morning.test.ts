import type { Database } from 'bun:sqlite';
import { readFileSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'bun:test';
import type { MorningChats } from '../../../shared/hub/types.js';
import { getMeta, openDb, type Profile, setMeta } from '../core/db.js';
import { applyChanges } from '../core/sync.js';
import { dueReminders } from '../jobs/remind.js';
import { morning, words } from './morning.js';
import { entriesOf, pick } from './pick.js';
import { NEVER } from '../focus/rules.js';
import { pushQueued } from '../slack/hold.js';
import { briefId, MAIL_QUEUE, morningTold, remindersRest, SLACK_QUEUE } from './told.js';

const at = (h: number, m = 0, day = 13) => new Date(2027, 0, day, h, m).getTime();
const NOW = at(8, 0);
const NONE: MorningChats = { chats: [], failed: [], built: [] };
const CHATS: MorningChats = {
  chats: [
    { id: 'c1', title: 'Online booking', mac: 'Studio', ask: 'question', text: 'Which day?' },
    { id: 'c2', title: 'Gift cards', mac: 'Laptop', ask: 'plan', text: 'The plan is ready to read' },
  ],
  failed: [{ chat: 'c3', title: 'Stock import', mac: 'Studio', line: 'The connection was lost', at: at(2, 14) }],
  built: [{ chat: 'c4', run: 'r4', title: 'Refunds', mac: 'Studio', line: 'One screen to look at.', at: at(3) }],
};

let db: Database;
let sent: [string, string][];
let macs: string[];
beforeEach(() => {
  db = openDb(':memory:');
  sent = [];
  macs = [];
});

const put = (
  id: string,
  fields: Record<string, string | number | null>,
  profile: Profile = 'work',
  t = at(20, 0, 12),
) =>
  applyChanges(db, [
    { table: 'items', id, profile, updated_at: t, fields: { title: id, text: id, status: 'open', ...fields } },
  ]);
const ask = (id: string, who: string, focus: Record<string, unknown> = {}, more = {}) =>
  put(id, {
    title: `Reply to ${who} about the vans`,
    source: 'slack',
    people: `${who} Berg · #rollout`,
    focus: JSON.stringify({ at: at(7), judged: at(7), ...focus }),
    ...more,
  });
const task = (id: string, due: number, more = {}) => put(id, { source: 'capture', at: due, ...more });
const meeting = (id: string, from: number, to: number, fields = {}) =>
  applyChanges(db, [
    {
      table: 'meetings',
      id,
      profile: 'work',
      updated_at: at(19, 0, 12),
      fields: { title: id, starts_at: from, ends_at: to, ...fields },
    },
  ]);
const picked = (chats = NONE, now = NOW) => pick(db, ['work', 'personal'], chats, now);
const run = (now = NOW, chats = NONE, goes = true) =>
  morning(
    db,
    now,
    {
      push: async (title, _sub, text) => {
        if (goes) sent.push([title, text]);
        return goes;
      },
      mac: async ({ title }) => macs.push(title) > 0,
    },
    async () => chats,
  );

describe('the brief', () => {
  it('names who waits first, then each chat, failure and build of the night, then a task', () => {
    ask('ada', 'Ada', { by: at(12), why: 'Ada books them at noon and waits for you' });
    task('Write the rollout plan ~1h30m', at(9));
    meeting('Review', at(8), at(14));
    expect(picked(CHATS).map((e) => [e.key, e.title, e.why])).toEqual([
      ['task:work:ada', 'Answer Ada about the vans', 'Ada books them at noon and waits for you.'],
      ['chat:c1', 'Online booking has a question', 'Which day?'],
      ['chat:c2', 'Gift cards has a plan', 'Read it before it starts.'],
      ['failed:c3', 'Stock import failed', 'It stopped at 02:14. The connection was lost.'],
      ['built:r4', 'Refunds is built', 'One screen to look at.'],
      [
        'task:work:Write the rollout plan ~1h30m',
        'Write the rollout plan ~1h30m',
        'It is due today, and you are free from 14:00.',
      ],
    ]);
    expect(picked(CHATS)[5].slot).toEqual([at(14), at(15, 30)]);
  });

  it('never has more than three asks and tasks, also with 100 open ones', () => {
    for (let i = 0; i < 100; i++) {
      task(`t${i}`, at(10, i % 60));
      ask(`a${i}`, `Kim${i}`);
    }
    expect(picked().map((e) => e.section)).toEqual(['asks', 'asks', 'tasks']);
  });

  it('leaves out what comes up later and puts people who ask the same together', () => {
    ask('later', 'Lin', { at: at(13) });
    task('off', at(9), { snoozed_until: at(12) });
    task('tomorrow', at(9, 0, 14));
    const same = JSON.stringify({ key: 'k', name: 'Design files', ask: 'Where?', reply: 'Here', more: 0 });
    ask('ada', 'Ada', {}, { same_ask: same });
    ask('grace', 'Grace', {}, { same_ask: same });
    expect(picked().map((e) => [e.key, e.title])).toEqual([['same:k', 'Answer Ada and Grace: Design files']]);
  });

  it('does not have the same thing two days in a row without a new reason', async () => {
    ask('ada', 'Ada');
    task('plan', at(9));
    await run(NOW, CHATS);
    const next = at(8, 0, 14);
    // Only the task, which is late now. A chat is named again, as the message stands for its own notification.
    const chats = { ...NONE, chats: [CHATS.chats[0]] };
    expect(picked(chats, next).map((e) => e.key)).toEqual(['chat:c1', 'task:work:plan']);
    db.prepare("UPDATE items SET focus = ? WHERE id = 'ada'").run(JSON.stringify({ at: 0, by: at(12, 0, 14) }));
    expect(picked(NONE, next)[0].key).toBe('task:work:ada');
  });
});

describe('the notification', () => {
  it('is one for a whole night, and what waited to be told alone is dropped', async () => {
    ask('ada', 'Ada', { by: at(12) });
    task('Pay the garage', at(22, 0, 12));
    task('Rolled', at(22), { rolled_from: at(22, 0, 12) });
    meeting('Planning', at(16, 0, 12), at(17, 0, 12), { transcript: 'done' });
    put('notes', { source: 'action', meeting_id: 'Planning' });
    setMeta(db, 'slack:unpushed', '[{"id":"ada"}]');
    expect(morningTold(db, NOW)).toBe(false);
    for (const m of [0, 1, 2]) await run(at(8, m), CHATS);
    expect(sent).toEqual([
      ['Ada needs an answer by noon', 'Then two chats that wait, Stock import, which failed, and more.'],
    ]);
    expect(macs).toEqual(['Ada needs an answer by noon']);
    expect(dueReminders(db, at(8, 2))).toEqual([]);
    expect(getMeta(db, 'slack:unpushed')).toBeFalsy();
    expect(morningTold(db, at(8, 2))).toBe(true);
  });

  it('keeps an urgent ask that a rule holds until later, so that its own notification comes', async () => {
    ask('ada', 'Ada', { by: at(12) });
    ask('lin', 'Lin', { at: at(13), told: 'r1' });
    ask('kim', 'Kim', { at: NEVER });
    for (const key of [SLACK_QUEUE, MAIL_QUEUE]) setMeta(db, key, '[{"id":"ada"},{"id":"lin"},{"id":"kim"}]');
    await run();
    expect(getMeta(db, MAIL_QUEUE)).toBe('[{"id":"lin"}]');
    const told: string[] = [];
    const push = (now: number) =>
      pushQueued<{ id: string }>(db, SLACK_QUEUE, [], true, async (a) => told.push(a.id) > 0, now);
    await push(at(8, 5));
    expect(told).toEqual([]);
    await push(at(13));
    expect(told).toEqual(['lin']);
  });

  it('comes only when something waits, and the quiet day still has its brief', async () => {
    meeting('Review', at(10, 30), at(11));
    await run(NOW, NONE);
    expect(sent).toEqual([]);
    const row = db.prepare('SELECT rows FROM briefs WHERE id = ?').get(briefId(NOW)) as { rows: string };
    expect(entriesOf(row.rows)).toEqual([]);
  });

  it('is tried again when it did not go out, with the same words', async () => {
    ask('ada', 'Ada');
    await run(NOW, NONE, false);
    db.prepare("UPDATE items SET status = 'done'").run();
    await run(at(8, 1));
    await run(at(8, 2));
    expect(sent).toEqual([['Ada waits for your answer', 'Ada asked yesterday.']]);
  });

  it('comes to the Macs once, also when the phone gets it later', async () => {
    ask('ada', 'Ada');
    await run(NOW, NONE, false);
    await run(at(8, 1), NONE, false);
    await run(at(8, 2));
    expect([macs.length, sent.length]).toEqual([1, 1]);
  });

  it('waits a few minutes for a server that restarts', async () => {
    const tell = { push: async () => true, mac: async () => true };
    expect(await morning(db, NOW, tell, async () => null)).toBeNull();
    expect(await morning(db, at(8, 1), tell, async () => CHATS)).toMatchObject({
      title: 'Online booking has a question',
    });
  });

  it('waits for 08:00, comes late when the hub was down, and leaves work out of the weekend', async () => {
    ask('ada', 'Ada');
    await run(at(7, 59));
    expect(sent).toEqual([]);
    await run(at(9, 0, 16));
    expect(sent).toEqual([]);
    await run(at(13, 0, 18));
    expect(sent).toHaveLength(1);
  });
});

describe('with quiet nights', () => {
  const file = path.join(os.homedir(), '.mekk/quiet.json');
  const was = readFileSync(file, 'utf8');
  const hours = (q: object) =>
    writeFileSync(file, JSON.stringify({ on: true, from: 22, to: 7, ring: false, at: 2, ...q }));
  afterEach(() => writeFileSync(file, was));

  it('comes when the night ends, for nine hours and once a day, and the reminders start after it', async () => {
    hours({ to: 9 });
    await run(at(8, 59), CHATS);
    expect(sent).toEqual([]);
    expect([remindersRest(db, at(8, 59)), morningTold(db, at(8, 59))]).toEqual([true, false]);
    expect(remindersRest(db, at(9))).toBe(true);
    await run(at(9), CHATS);
    expect([sent.length, remindersRest(db, at(9, 1)), remindersRest(db, at(17))]).toEqual([1, false, true]);
    hours({ to: 10 });
    await run(at(10), CHATS);
    expect(sent).toHaveLength(1);
    hours({ to: 7 });
    await run(at(16, 0, 14), CHATS);
    expect([sent.length, remindersRest(db, at(16, 0, 14))]).toEqual([1, false]);
  });
});

describe('the words', () => {
  const said = (news: Partial<MorningChats>) => words(picked({ ...NONE, ...news }));

  it('puts chats of one kind together and names at most two more', () => {
    ask('lin', 'Lin');
    const { chats, built, failed } = CHATS;
    expect(said({ chats, built })).toEqual({
      title: 'Lin waits for your answer',
      text: 'Then two chats that wait, and Refunds, which is built.',
    });
    db.prepare("UPDATE items SET status = 'done'").run();
    expect(said({ chats: [...chats, chats[0]], failed })?.text).toBe(
      'Then two more chats that wait, and Stock import, which failed.',
    );
    expect(said({ built })).toEqual({ title: 'Refunds is built', text: 'One screen to look at.' });
    expect(said({})).toBeNull();
  });
});
