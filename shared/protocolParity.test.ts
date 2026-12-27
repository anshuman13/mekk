import { describe, expect, it } from 'bun:test';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const root = join(import.meta.dir, '..');

function protocolParity(protocolTs: string, protocolKt: string): string[] {
  const union = protocolTs.slice(protocolTs.indexOf('export type ServerMessage =')).split('\n\n')[0];
  const sent = new Set([...union.matchAll(/type: '(\w+)'/g)].map((m) => m[1]));
  const start = protocolKt.indexOf('fun parseMessage(');
  const body = protocolKt.slice(start, protocolKt.indexOf('\n}\n', start));
  const branches = [...body.matchAll(/^\s*"(\w+)" ->/gm)].map((m) => m[1]);
  const ignoredList = protocolKt.match(/IGNORED = setOf\(([^)]*)\)/)?.[1] ?? '';
  const ignored = [...ignoredList.matchAll(/"(\w+)"/g)].map((m) => m[1]);
  const out: string[] = [];
  for (const t of sent)
    if (!branches.includes(t) && !ignored.includes(t)) out.push(`${t} has no parseMessage branch or IGNORED entry`);
  for (const t of branches)
    if (!sent.has(t)) out.push(`parseMessage has a branch for ${t}, which the server never sends`);
  for (const t of ignored) {
    if (!sent.has(t)) out.push(`IGNORED lists ${t}, which the server never sends`);
    if (branches.includes(t)) out.push(`${t} is in IGNORED and has a branch`);
  }
  return out;
}

describe('protocol parity', () => {
  it('holds for shared/protocol.ts and net/Protocol.kt', () => {
    const kotlin = readFileSync(
      join(root, 'android/app/src/main/kotlin/no/pradhan/agentview/nativeapp/net/Protocol.kt'),
      'utf8',
    );
    expect(protocolParity(readFileSync(join(root, 'shared/protocol.ts'), 'utf8'), kotlin)).toEqual([]);
  });
});
