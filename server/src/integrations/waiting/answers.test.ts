import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { beforeEach, describe, expect, it } from 'bun:test';
import type { Answered } from '../../../../shared/chat/answeredBy.js';
import type { ClientMessage, PendingPermission, PendingRequest } from '../../../../shared/protocol.js';
import { Answers } from './answers.js';
import { actFor, askOfBuild, askOfRequest } from './asks.js';
import { placesOf } from './places.js';
import type { WaitingRow } from './rows.js';
import { Away, type Target } from './targets.js';

const ask = (id: string, input: Record<string, unknown> = { command: 'ls' }): PendingPermission => ({
  id,
  kind: 'permission',
  toolName: 'Bash',
  title: 'Can it run this command?',
  input,
  canAlwaysAllow: false,
});
const pick = (id: string, ...labels: string[]): PendingRequest => ({
  id,
  kind: 'question',
  questions: [{ question: 'Expire?', header: '', options: labels.map((label) => ({ label, description: '' })) }],
});

type Mac = { open: PendingRequest[]; sent: ClientMessage[]; away?: boolean; answered?: Answered };
let macs: Record<string, Mac> = {};
let dir = '';

const target = (from = ''): Target => {
  const mac = macs[from];
  const reach = () => {
    if (mac.away) throw new Away('asleep');
  };
  return {
    pending: async () => {
      reach();
      return mac.open;
    },
    send: async (_, msg) => {
      reach();
      mac.sent.push(msg);
      if ('id' in msg) mac.open = mac.open.filter((r) => r.id !== msg.id);
    },
    build: async () => null,
    act: async () => undefined,
    answered: async () => mac.answered ?? null,
  };
};
const row = (from: string, request: PendingRequest, more: Partial<WaitingRow> = {}): WaitingRow => ({
  chat: 'c1',
  title: 'Online booking',
  mac: from || 'Studio',
  since: 1,
  id: request.id,
  ask: request.id,
  asks: [request.id],
  ...(from && { from }),
  ...askOfRequest(request),
  ...more,
});
const answers = () => new Answers({ target, changed: () => undefined, file: path.join(dir, 'kept.json') });
const shows = (a: Answers, rows: WaitingRow[] = []) =>
  placesOf({ rows, kept: a.waiting(), note: a.noteNow(), up: (r) => !macs[r.from ?? ''].away }, 'app').map((p) =>
    p.id === 'waiting-line' ? p.body : [p.title, p.subtitle, p.body, ...(p.buttons ?? []).map((b) => b.label)],
  );

beforeEach(() => {
  dir = fs.mkdtempSync(path.join(os.tmpdir(), 'answers-'));
  macs = {
    '': { open: [ask('p1')], sent: [] },
    Laptop: { open: [ask('p2')], sent: [] },
    Attic: { open: [pick('q3', 'After 2 years', 'Never')], sent: [] },
  };
});

describe('an answer in a notification', () => {
  it('reaches only its own Mac, also when the chats have the same id', async () => {
    const a = answers();
    await a.press(row('Laptop', ask('p2')), 'allow');
    await a.press(row('Attic', pick('q3', 'After 2 years', 'Never')), 'pick:1');
    expect(macs[''].sent).toEqual([]);
    expect(macs.Laptop.sent).toEqual([{ type: 'permission', id: 'p2', allow: true }]);
    expect(macs.Attic.sent).toEqual([{ type: 'answer', id: 'q3', answers: { 'Expire?': 'Never' } }]);
  });

  it('is not given to a request that was answered meanwhile', async () => {
    const a = answers();
    macs[''] = { open: [ask('p9')], sent: [], answered: { how: 'allowed', on: 'phone' } };
    await a.press(row('', ask('p1')), 'allow');
    expect(macs[''].sent).toEqual([]);
    expect(shows(a)).toEqual([['Online booking, on Studio', 'Already answered', 'You allowed it on the phone.']]);
  });

  it('never allows what must be read first, whatever the button says', async () => {
    const a = answers();
    macs[''].open = [{ ...ask('p1'), confirmFirst: true }];
    await a.press(row('', ask('p1')), 'allow');
    expect(macs[''].sent).toEqual([]);
    expect(shows(a)[0].slice(1, 3)).toEqual(['Not sent', 'Open the chat to answer']);
  });

  it('asks what to do instead after Deny, and sends your words or a stop', async () => {
    const a = answers();
    const r = row('', ask('p1'));
    await a.press(r, 'deny');
    expect(shows(a)).toEqual([
      ['Online booking, on Studio', 'Denied. What should it do instead?', '', 'Reply', 'Nothing, just stop'],
    ]);
    await a.press(r, 'words', 'Use the list from December');
    expect(shows(a)).toEqual([]);
    await a.press(r, 'stop');
    expect(macs[''].sent.map((m) => m.type)).toEqual(['permission', 'prompt', 'interrupt']);
  });

  it('has no second step for the request of a task of a build', async () => {
    const a = answers();
    await a.press(row('', ask('p1'), { ofTask: true }), 'deny');
    expect(shows(a)).toEqual([]);
  });
});

describe('an answer for a Mac that is away', () => {
  it('is kept over a restart, sent once when the Mac is back, and never twice', async () => {
    macs.Laptop.away = true;
    await answers().press(row('Laptop', ask('p2')), 'allow');
    const a = answers();
    expect(shows(a)).toEqual([
      [
        'Online booking, on Laptop',
        'Your answer has not arrived',
        'Laptop is asleep or offline. “Allow” is kept and goes out when it is back.',
        'Retry',
        'Take it back',
      ],
    ]);
    macs.Laptop.away = false;
    await Promise.all([a.sendAll('Laptop', true), a.sendAll('Laptop', true), a.sendAll('Attic', true)]);
    expect(macs.Laptop.sent).toHaveLength(1);
    expect(shows(a)).toEqual([]);
  });

  it('stands in the line while a chat waits on a Mac that answers', async () => {
    macs.Laptop.away = true;
    const a = answers();
    await a.press(row('Laptop', ask('p2')), 'allow');
    const asks = row('Attic', pick('q3', 'After 2 years', 'Never'), { title: 'Gift cards' });
    expect(shows(a, [asks])).toEqual([
      ['Gift cards, on Attic', 'Expire?', '', 'After 2 years', 'Never', 'Reply'],
      'Your answer to Online booking waits for Laptop',
    ]);
  });

  it('is not sent once you took it back', async () => {
    macs.Laptop.away = true;
    const a = answers();
    await a.press(row('Laptop', ask('p2')), 'deny');
    a.takeBack(a.waiting()[0].key);
    macs.Laptop.away = false;
    await a.sendAll('Laptop', true);
    expect(macs.Laptop.sent).toEqual([]);
  });

  it('is not sent when the request was answered there meanwhile', async () => {
    macs.Laptop.away = true;
    const a = answers();
    await a.press(row('Laptop', ask('p2')), 'allow');
    macs.Laptop = { open: [], sent: [], answered: { how: 'denied', on: 'phone' } };
    await a.sendAll('Laptop', true);
    expect(macs.Laptop.sent).toEqual([]);
    expect(shows(a)[0].slice(1, 3)).toEqual(['Already answered', 'You denied it on the phone.']);
  });
});

describe('what a notification offers', () => {
  const labels = (r: PendingRequest) => askOfRequest(r).buttons.map((b) => b.label);

  it('has Allow only when the whole request is there', () => {
    expect(labels(ask('p'))).toEqual(['Deny', 'Allow']);
    expect(labels(ask('p', { command: 'a'.repeat(200) }))).toEqual(['Deny', 'Open']);
    expect(labels({ ...ask('p'), confirmFirst: true })).toEqual(['Deny', 'Open']);
    expect(labels({ ...ask('p'), toolName: 'ExitPlanMode' })).toEqual(['Open']);
  });

  it('numbers the answers that have no button', () => {
    const asked = askOfRequest(pick('q', 'A', 'B', 'C', 'D'));
    expect(asked).toEqual({
      text: 'Expire?',
      detail: '1. A\n2. B\n3. C\n4. D',
      buttons: [{ id: 'reply', label: 'Reply', reply: true }],
    });
  });

  it('answers the question of a build only while it asks the same', () => {
    const q = {
      kind: 'task' as const,
      task: 3,
      needs: { text: 'Pay back?', answers: [{ text: 'Yes', result: '80 kr' }] },
    };
    const asked = askOfBuild('r', q);
    expect(actFor([q], asked, 'reply', '1')).toEqual({ op: 'answer', task: 3, text: 'Yes' });
    expect(actFor([{ ...q, needs: { text: 'Another?' } }], asked, 'reply', '1')).toBeUndefined();
    const check = {
      kind: 'check' as const,
      line: 'bun test',
      needs: {
        text: 'Run it?',
        answers: [
          { text: 'Run', result: '' },
          { text: 'No', result: '' },
        ],
      },
    };
    expect(actFor([check], askOfBuild('r', check), 'pick:1', 'No')).toEqual({
      op: 'check',
      line: 'bun test',
      run: false,
    });
    expect(actFor([check], askOfBuild('r', check), 'pick:1', '')).toBeUndefined();
  });
});
