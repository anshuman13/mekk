import path from 'node:path';
import type { BoardWait, BuildView, ChatRun, LiveChat, PendingRequest } from '../../../../shared/protocol.js';
import type { BannerLine } from '../../../../shared/node/banner.js';
import type { pushNtfy } from '../../../../shared/node/ntfy.js';
import { errText } from '../../../../shared/util.js';
import type { Host } from '../../host/client.js';
import { STATE_DIR } from '../../config.js';
import { log } from '../../log.js';
import { phoneSeen } from '../../presence.js';
import { type NoticeKinds, noticeKinds } from '../../settings.js';
import { Answers } from './answers.js';
import { BoardWaits, inOrder } from './board.js';
import { cardOf, type OtherCard } from './card.js';
import { askKind } from './asks.js';
import { wasCut } from './cutInput.js';
import type { MorningChats } from '../../../../shared/hub/types.js';
import { atNight, lastMorning, type Quiet } from '../../../../shared/quiet.js';
import { Endings, NOTHING_ENDED, type Ended } from './ended.js';
import { Hours } from './hours.js';
import { Morning, morningId, type Said } from './morning.js';
import { Peers, type OwnRows } from './peers.js';
import { Places, type PlaceId } from './places.js';
import { Pushes, type ToldRow } from './pushes.js';
import { Rang } from './rang.js';
import { keyOf, rowOf, waitsOf, type BuildAsks, type WaitingRow, type Waits } from './rows.js';
import { otherMac, thisMac, type Target } from './targets.js';

const LATELY = 50;
const nameOf = (r: WaitingRow) => `${keyOf(r)} ${r.id}`;

const SOON_MS = 200;
// A stop time that has passed changes no message of the host.
const EVERY_MS = 5000;
// By then a run has its reason, and one that went on by itself no longer waits.
const SETTLE_MS = 2000;

type Deps = {
  live: { chats: Map<string, LiveChat>; runs: ChatRun[] };
  onScreen: () => Set<string>;
  host: Pick<Host, 'req'>;
  muted: (sessionId: string) => Promise<boolean>;
  mac: () => string;
  app: string;
  banner: (line: BannerLine) => boolean;
  // Sends to the phone, and whether you use the desktop app now.
  push: typeof pushNtfy;
  desktop: () => boolean;
  rang?: Rang;
  // Where the kept files are.
  dir?: string;
  // The addresses of the other Macs, and what sends an answer to one.
  peers?: () => Promise<string[]>;
  other?: (base: string) => Target;
  now?: () => number;
  // What the apps show of it changed.
  tell?: () => void;
  // The switches of this Mac.
  kinds?: () => NoticeKinds;
  // Where the hours of the quiet nights are kept.
  quiet?: string;
  phoneSeen?: () => boolean;
};

// place: the notification it was on; a card in an app has none.
type Press = { place?: PlaceId | 'morning'; row?: string; request?: string; button: string; text?: string };

// The chats that wait for you, of this Mac and of the others, and the notifications about them.
export class Waiting {
  private rang: Rang;
  private places: Places;
  private pushes: Pushes;
  private clock: NodeJS.Timeout | undefined;
  private timer: NodeJS.Timeout | undefined;
  private busy: Promise<void> | undefined;
  private again = false;
  private seen = new Map<string, number>();
  private questions = new Map<string, BuildAsks | undefined>();
  private whole = new Map<string, PendingRequest>();
  // This Mac's own, once they are known, and who follows them.
  private own: OwnRows | undefined;
  private followers = new Set<(own: OwnRows) => void>();
  private peers: Peers;
  private answers: Answers;
  private morning: Morning;
  private endings: Endings;
  private board: BoardWaits;
  readonly hours: Hours;
  // Whether it was night at the last look.
  private night = false;
  private all: WaitingRow[] = [];
  private ended: Ended = NOTHING_ENDED;
  private told = '';
  // What the places showed lately, for a press that comes when its request has just gone.
  private lately = new Map<string, WaitingRow>();

  constructor(private d: Deps) {
    const dir = d.dir ?? STATE_DIR;
    this.rang = d.rang ?? new Rang(path.join(dir, 'rang.json'));
    const other = d.other ?? otherMac;
    this.answers = new Answers({
      target: (from) => (from ? other(from) : thisMac(d.host)),
      changed: this.changed,
      file: path.join(dir, 'kept-answers.json'),
    });
    this.hours = new Hours(dir, d.phoneSeen ?? phoneSeen, this.changed, d.quiet, (hours) => {
      void d.push('', '', '', '', '', { kind: 'quiet', hours });
    });
    this.morning = new Morning(dir);
    this.endings = new Endings(d.host, d.muted);
    this.board = new BoardWaits(d.host);
    this.peers = new Peers({
      find: d.peers ?? (async () => []),
      changed: this.changed,
      heard: (url, { mac, quiet, phone, said }) => {
        if (mac && quiet) this.hours.heard(url, mac, quiet, phone);
        if (said) this.morning.take(said);
      },
      back: (url) => void this.answers.sendAll(url, true),
    });
    this.places = new Places(d.banner, d.app);
    this.pushes = new Pushes(d.push, d.app, path.join(dir, 'told-phone.json'));
  }

  // Before the first list of the host nothing is known. A host that restarts starts it again.
  start() {
    this.clock ??= setInterval(() => {
      this.places.flush();
      for (const url of ['', ...this.peers.urls()]) if (!url || this.peers.up(url)) void this.answers.sendAll(url);
      this.changed();
    }, EVERY_MS).unref();
    this.peers.start();
    this.changed();
  }

  changed = () => {
    if (!this.clock) return;
    this.timer ??= setTimeout(() => {
      this.timer = undefined;
      void this.update();
    }, SOON_MS);
  };

  // One at a time, and once more when something changed meanwhile.
  update(): Promise<void> {
    if (this.busy) {
      this.again = true;
      return this.busy;
    }
    this.busy = this.look()
      .catch((err) => log('waiting', 'could not read what waits', err))
      .then(() => {
        this.busy = undefined;
        if (!this.again) return;
        this.again = false;
        return this.update();
      });
    return this.busy;
  }

  private now = () => (this.d.now ?? Date.now)();

  private async look() {
    const waits = this.settled(waitsOf(this.d.live.chats, this.d.live.runs));
    const away: Waits[] = [];
    const silent: Waits[] = [];
    const seen = this.d.onScreen();
    for (const w of waits) {
      const muted = w.sessionId ? await this.d.muted(w.sessionId).catch(() => false) : false;
      (muted || seen.has(w.chat) ? silent : away).push(w);
    }
    const asked = await Promise.all(away.map((w) => this.row(w)));
    const rows = asked.map((a) => a.row);
    this.pushes.tell({ rows: asked, silent, rings: this.rang.rings, desktop: this.d.desktop() });
    const phone = this.hours.phoneAt();
    const quiet = this.hours.read();
    const now = this.now();
    const { chats, runs } = this.d.live;
    const ended = await this.endings.since(lastMorning(quiet, now).from, chats, runs, this.d.mac(), now);
    this.ended = ended;
    // The notifications must come also when the Board cannot be read.
    const board = await this.board.read(chats, runs).catch((err) => {
      log('waiting', 'could not read what waits on the Board', err);
      return [];
    });
    const { said } = this.morning;
    this.tell({
      rows,
      seen: silent.flatMap((w) => w.asks),
      mac: this.d.mac(),
      quiet,
      ...(phone !== undefined && { phone }),
      ended,
      board,
      ...(said && { said }),
    });
    // One you looked at comes back without a sound.
    this.rang.note([...silent, { asks: this.peers.seen() }]);
    this.show([...rows, ...this.peers.rows()].sort((a, b) => a.since - b.since));
    this.tellApps();
  }

  private tellApps() {
    const now = JSON.stringify([this.others(), this.boardWaits()]);
    if (now === this.told) return;
    this.told = now;
    this.d.tell?.();
  }

  // At night, and while Needs you is off, the places stand empty. What waited at night is in the message of the morning.
  private show(all: WaitingRow[]) {
    const rows = all.filter((r) => !this.answers.has(r));
    this.all = rows;
    for (const r of rows) this.lately.set(nameOf(r), r);
    for (const name of [...this.lately.keys()].slice(0, -LATELY)) this.lately.delete(name);
    const quiet = this.hours.read();
    const dark = this.nightFalls(quiet) && !quiet.ring;
    const off = !(this.d.kinds ?? noticeKinds)().needs;
    if (off) this.rang.note(rows);
    const morning = this.morning.look({ now: this.now(), quiet, rows });
    this.rang.note(morning.silent);
    this.sayMorning(morning);
    if (dark || off) {
      this.answers.takePop();
      this.places.show({ rows: [], kept: [], up: () => true }, this.rang.rings);
      return;
    }
    const note = this.answers.noteNow();
    const up = (r: WaitingRow) => !r.from || this.peers.up(r.from);
    this.places.show(
      { rows: morning.rows, kept: this.answers.waiting(), note, up },
      this.rang.rings,
      this.answers.takePop(),
    );
    this.rang.note(morning.rows);
  }

  // When the night begins Mekk's older notifications go. Tried again until the menu bar app took it.
  private nightFalls(quiet: Quiet) {
    const night = atNight(quiet, this.now());
    if (!night) this.night = false;
    else if (!this.night && this.d.banner({ clear: true })) {
      this.night = true;
      this.places.cleared();
    }
    return night;
  }

  // It always rings, also while Needs you is off. Tried again until the menu bar app took it.
  private sayMorning({ show, remove }: ReturnType<Morning['look']>) {
    if (remove && this.d.banner({ remove: 'morning' })) this.morning.wasRemoved();
    if (!show) return;
    const line: BannerLine = {
      id: 'morning',
      title: show.title,
      subtitle: '',
      body: show.text,
      url: `${this.d.app}/?view=go`,
      buttons: [{ id: 'open', label: 'Go through it', open: true }],
    };
    if (this.d.banner(line)) this.morning.wasShown(show);
  }

  // Mordin's message, which all Macs show.
  async say(words: Pick<Said, 'title' | 'text'>) {
    this.morning.take({ ...words, at: this.now() });
    await this.update();
  }

  // You opened the message on a device, or started the day, so it goes from all of them.
  opened = () => {
    const said = this.morning.open();
    if (!said) return;
    void this.d.push('', '', '', '', '', { kind: 'answered', ask: morningId(said) });
    this.changed();
  };

  // What the message of the morning is made of, from all Macs. Undefined until the host has told what there is.
  forMorning(since: number): MorningChats | undefined {
    if (!this.own) return undefined;
    const all = [this.ended, ...this.peers.ended()];
    const late = <E extends { at: number }>(list: E[]) => list.filter((e) => e.at >= since).sort((a, b) => a.at - b.at);
    return {
      chats: this.all.map((r) => ({ id: r.chat, title: r.title, mac: r.mac, ask: askKind(r), text: r.text })),
      failed: late(all.flatMap((e) => e.failed)),
      built: late(all.flatMap((e) => e.built)),
    };
  }

  // What the menu of the menu bar app lists, the longest wait first.
  list = () =>
    this.all.map((r) => ({
      title: r.from ? `${r.title}, on ${r.mac}` : r.title,
      text: r.text,
      url: `${r.from ?? this.d.app}/?chat=${r.chat}`,
    }));

  // For the cards of the apps: the chats that wait on the other Macs, and what ended on all of them.
  others = (): { rows: OtherCard[] } & Ended => {
    const all = [this.ended, ...this.peers.ended()];
    return {
      rows: this.all.flatMap((r) => (r.from ? [cardOf(r, r.from)] : [])),
      failed: all.flatMap((e) => e.failed),
      built: all.flatMap((e) => e.built),
    };
  };

  // What waits of the tasks of the Board. The button of one on a Mac that is away could not open anything.
  boardWaits = (): BoardWait[] => inOrder([...(this.own?.board ?? []), ...this.peers.board()]);

  private tell(own: OwnRows) {
    if (JSON.stringify(own) === JSON.stringify(this.own)) return;
    this.own = own;
    for (const f of this.followers) f(own);
  }

  // This Mac's own chats for another Mac, now and on each change. Those of other Macs are never passed on.
  follow = (tell: (own: OwnRows) => void) => {
    this.followers.add(tell);
    if (this.own) tell(this.own);
    return () => void this.followers.delete(tell);
  };

  // A press on a notification. False when nobody knows its request, as after a restart: it is shown again then.
  press({ place, row, request, button, text }: Press): boolean {
    if (place === 'morning') {
      if (button === 'open') this.opened();
      else this.morning.swipe();
      return true;
    }
    if (place) this.places.pressed(place);
    if (button === 'open' || !row || !request) return true;
    if (button === 'retry') void this.answers.retry(request);
    else if (button === 'back') this.answers.takeBack(request);
    else {
      const asked = this.lately.get(`${row} ${request}`);
      if (!asked) return false;
      void this.answers.press(asked, button, text, !place);
    }
    return true;
  }

  private settled(waits: Waits[], now = Date.now()) {
    const ids = new Set(waits.flatMap((w) => w.asks));
    for (const id of this.seen.keys()) if (!ids.has(id)) this.seen.delete(id);
    return waits.filter((w) => {
      if (!w.run || w.run.engine || w.asks.length > 1) return true;
      const at = this.seen.get(w.asks[0]) ?? now;
      this.seen.set(w.asks[0], at);
      if (now - at >= SETTLE_MS) return true;
      setTimeout(this.changed, SETTLE_MS - (now - at)).unref();
      return false;
    });
  }

  // Whether you use the desktop app, for the phone, which then makes no sound.
  desktop = () => this.d.desktop();

  private async row(w: Waits): Promise<ToldRow> {
    const question = w.run?.engine && !w.request ? await this.question(w, w.run) : undefined;
    const waits = { ...w, ...(w.request && { request: await this.full(w.chat, w.request) }) };
    return { row: rowOf(waits, this.d.mac(), question), waits, ...(question && { question }) };
  }

  // Long input is cut in the live list. A request that cannot be read stays cut, so it has no Allow.
  private async full(chat: string, request: PendingRequest) {
    if (request.kind !== 'permission' || !wasCut(request.input)) return request;
    const known = this.whole.get(request.id);
    if (known) return known;
    const open = await thisMac(this.d.host)
      .pending(chat)
      .catch(() => []);
    const found = open.find((r) => r.id === request.id);
    if (this.whole.size > 50) this.whole.clear();
    if (found) this.whole.set(request.id, found);
    return found ?? request;
  }

  // The live list only says that a build asks something. Read once for each question.
  private async question(w: Waits, run: ChatRun) {
    const key = JSON.stringify([run.id, run.rounds.filter((r) => r.outcome === 'question')]);
    if (this.questions.has(key)) return this.questions.get(key);
    try {
      const view = await this.d.host.req<BuildView | null>({ op: 'build', id: w.chat, run: run.id, ask: 'view' });
      const asks = view?.questions.find((q): q is BuildAsks => q.kind !== 'request');
      if (this.questions.size > 50) this.questions.clear();
      this.questions.set(key, asks);
      return asks;
    } catch (err) {
      const why = errText(err);
      log('waiting', `could not read what build ${run.id} asks: ${why}`);
      // The chat of the build is closed. A host that is away is asked again.
      if (!why.startsWith('The agent host')) this.questions.set(key, undefined);
      return undefined;
    }
  }
}
