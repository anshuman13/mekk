import { existsSync, readFileSync, readdirSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';

// One line on each part of Tilework, from its own pages in the version the desktop app is built with. Cargo keeps that
// checkout, which has the pages of the phone too.

const LOCK = path.resolve(import.meta.dir, '../../../desktop/Cargo.lock');
const CHECKOUTS = path.join(os.homedir(), '.cargo/git/checkouts');
const WEB = 'https://github.com/anshuman13/tilework';
const APPS = { desktop: 'gpui/docs/components', phone: 'compose/docs/components' };
// How the parts go together: a page of rules, then a page on each subject.
const RULES = { desktop: 'gpui/docs/components.md', phone: 'compose/docs/components.md' };
const SUBJECTS = { desktop: ['gpui/docs/foundations', 'gpui/docs/patterns'], phone: [] };

function checkout() {
  const commit = /tilework[^"]*#([0-9a-f]{40})/.exec(readFileSync(LOCK, 'utf8'))?.[1];
  if (!commit || !existsSync(CHECKOUTS)) return;
  return readdirSync(CHECKOUTS)
    .filter((name) => name.startsWith('tilework-'))
    .map((name) => path.join(CHECKOUTS, name, commit.slice(0, 7)))
    .find((dir) => existsSync(path.join(dir, APPS.desktop)));
}

function lines(dir: string) {
  return readdirSync(dir)
    .filter((name) => name.endsWith('.md'))
    .sort()
    .flatMap((name) => {
      const summary = /^summary: (.+)$/m.exec(readFileSync(path.join(dir, name), 'utf8'))?.[1];
      return summary ? [`- ${name.slice(0, -3)}: ${summary}`] : [];
    });
}

export function partsIndex(app: keyof typeof APPS) {
  const root = checkout();
  if (!root) return `The pages are in ${WEB}/tree/main/${APPS[app]}.\n`;
  const dir = path.join(root, APPS[app]);
  return [
    `The parts of Tilework for the ${app}. Each has its page at \`${dir}/<name>.md\`.`,
    '',
    ...lines(dir),
    '',
    `How to choose and combine them: \`${path.join(root, RULES[app])}\`.`,
    ...SUBJECTS[app].flatMap((sub) => {
      const at = path.join(root, sub);
      return ['', `More, each at \`${at}/<name>.md\`:`, '', ...lines(at)];
    }),
    '',
  ].join('\n');
}
