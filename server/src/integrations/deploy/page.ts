// The words of Going live, so both apps say the same. Days and times go out as ISO and the apps write them.
import type { DeployChange, DeployChecks, DeployEnv, DeployLive, DeployRecord } from '../../../../shared/protocol.js';

export const count = (n: number) => `${n} ${n === 1 ? 'change' : 'changes'}`;

const capital = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
const and = (list: string[]) =>
  list.length < 2 ? list.join('') : `${list.slice(0, -1).join(', ')} and ${list.at(-1)}`;

// The names in a sentence, the first four when there are many.
export function names(list: string[], most = 4) {
  return and(list.length > most ? [...list.slice(0, most), `${list.length - most} more`] : list);
}

// "Merge the header (#12)" is one title with the number GitHub adds to it.
export const titleOf = (title: string) => title.replace(/ \(#\d+\)$/, '');

const plain = (label: string) =>
  capital(
    label
      .split(':')[0]
      .replace(/[-_]+/g, ' ')
      .replace(/\bprod\b/i, 'production'),
  );

// The part after ":" stays only when two places would have the same name.
export function placeName(label: string, all: string[]) {
  const name = plain(label);
  const part = label.split(':').slice(1).join(':');
  return part && all.filter((l) => plain(l) === name).length > 1 ? `${name} (${part})` : name;
}

export const inWords = (place: string) => place.replace(/^Production/, 'production');

const isOut = (e: DeployEnv, sha: string) => !!e.deployed && (e.deployed.sha === sha || e.behind === 0);

function liveTitle(e: DeployEnv, sha: string, main: string) {
  if (!e.deployed) return 'Nothing is out yet';
  if (isOut(e, sha)) return 'Everything is out';
  if (e.behind === null) return `${main} is not out`;
  return `${count(e.behind)} ${e.behind === 1 ? 'is' : 'are'} not out`;
}

// The first production place that main is not out on, or the first one when it is out on all.
export function liveOf(envs: DeployEnv[], head: { sha: string; branch: string }, checks: DeployChecks) {
  const places = envs.filter((e) => e.production);
  const e = places.find((p) => !isOut(p, head.sha)) ?? places[0];
  if (!e) return null;
  const rests = isOut(e, head.sha) || !!e.running || checks.state === 'running';
  const act = rests ? null : checks.state === 'failed' ? 'fix' : 'deploy';
  const live: DeployLive = {
    env: e.name,
    title: liveTitle(e, head.sha, head.branch),
    checks,
    act,
    button: act === 'fix' ? 'Ask for a fix' : act ? `Deploy to ${e.words}` : '',
  };
  return live;
}

type News = { count: number; lost: number; changes: DeployChange[] } | null;

const isBranch = (branch: string, main: string) => !!branch && branch !== main;

export function goingTitle(d: DeployRecord, main: string, to: string, news: News) {
  if (isBranch(d.branch, main)) return `${d.branch} is going out to ${to}`;
  if (news?.count) return `${count(news.count)} ${news.count === 1 ? 'is' : 'are'} going out to ${to}`;
  return `${news?.lost ? 'An earlier version' : main} is going out to ${to}`;
}

// What is sent and what runs there now, for the question about it.
export type Sent = {
  what: string;
  isMain: boolean;
  main: string;
  to: string;
  production: boolean;
  same: boolean;
  now: { branch: string } | null;
  news: News;
  checks: DeployChecks;
  // How many of the changes were taken back there; whole when main has nothing else.
  taken?: { count: number; whole: boolean } | null;
};

function replaces({ now, same, main, isMain }: Sent) {
  if (!now) return 'Nothing runs there yet.';
  if (same) return 'The same version runs there now.';
  if (isBranch(now.branch, main)) return `It replaces ${now.branch}.`;
  return isMain ? '' : `It replaces ${main}.`;
}

const gone = (lost = 0) => (lost ? `${count(lost)} that ${lost === 1 ? 'is' : 'are'} there now will be gone.` : '');

function carefulWords({ checks, news }: Sent) {
  const n = checks.failed.length;
  const question =
    checks.state === 'running'
      ? 'Deploy while checks still run?'
      : n
        ? `Deploy with ${n} failed ${n === 1 ? 'check' : 'checks'}?`
        : 'Deploy with failed checks?';
  const said = checks.state === 'failed' && n ? `${names(checks.failed)} failed.` : `${checks.text}.`;
  const what = !news?.count
    ? 'it as it is'
    : news.count === 1
      ? 'this change as it is'
      : `these ${count(news.count)} as they are`;
  return { question, said, customers: `Customers get ${what}.` };
}

const wasTaken = (n: number) => `${n === 1 ? 'It was' : 'They were'} taken back there`;

// Changes that were taken back go out again only on purpose.
function againOf({ isMain, taken, news, checks, production }: Sent) {
  if (!isMain || !taken?.count || !news?.count) return null;
  const n = taken.count;
  const said = taken.whole
    ? `${wasTaken(n)}, and nothing has changed since.`
    : `${n} of the ${count(news.count)} ${n === 1 ? 'was' : 'were'} taken back there.`;
  const customers = production ? `Customers get ${news.count === 1 ? 'it' : 'them'} when it is done.` : '';
  return {
    question: `Send the ${count(news.count)} again?`,
    detail: [said, customers, `${checks.text}.`].filter(Boolean).join(' '),
    action: 'Deploy',
    careful: true,
  };
}

export function questionOf(s: Sent) {
  const careful = s.production && (s.checks.state === 'failed' || s.checks.state === 'running');
  if (careful) {
    const { question, said, customers } = carefulWords(s);
    const detail = [said, customers, replaces(s), gone(s.news?.lost)].filter(Boolean).join(' ');
    return { question, detail, action: 'Deploy anyway', careful };
  }
  const again = againOf(s);
  if (again) return again;
  const changes = s.isMain && s.news?.count && !isBranch(s.now?.branch ?? '', s.main) ? s.news.count : 0;
  const customers = s.production && `Customers get ${changes > 1 ? 'them' : 'it'} when it is done.`;
  return {
    question: `Deploy ${changes ? count(changes) : s.what} to ${s.to}?`,
    detail: [replaces(s), gone(s.news?.lost), customers, `${s.checks.text}.`].filter(Boolean).join(' '),
    action: 'Deploy',
    careful,
  };
}

// What a notification says of a deploy that ended.
export type Telling = { out: string; about: string; to: string; production: boolean };

export function toldOf(
  sent: { what: string; back: boolean; isMain: boolean; news: News },
  to: string,
  production: boolean,
): Telling {
  const { what, back, isMain, news } = sent;
  const n = news?.count ?? 0;
  const out = back
    ? `${production ? 'Customers have' : `${to} has`} the version you put back`
    : production && isMain && n
      ? `Customers have your ${n === 1 ? 'change' : count(n)}`
      : `${what} is on ${to}`;
  return { out, about: isMain && !back ? names(news?.changes.map((c) => c.title) ?? [], 3) : '', to, production };
}

export type End = { how: 'out' | 'failed' | 'silent' | 'replaced'; step: string };

export function endWords({ out, about, to, production }: Telling, { how, step }: End) {
  if (how === 'out') return { title: out, body: about };
  if (how === 'replaced') return { title: `A newer deploy to ${to} took over`, body: about };
  if (how === 'silent')
    return { title: `No word from the deploy to ${to}`, body: 'The deploy service has not answered for an hour.' };
  const still = production ? 'Customers still have the version from before.' : '';
  return {
    title: `The deploy to ${to} failed`,
    body: [step && `It stopped at ${step}.`, still].filter(Boolean).join(' '),
  };
}
