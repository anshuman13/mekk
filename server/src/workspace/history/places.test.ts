import { readFileSync } from 'node:fs';
import path from 'node:path';
import { expect, it } from 'bun:test';
import type { ConflictFile, ConflictState } from '../../../../shared/protocol.js';
import { post, route, tempRepo, write } from './testRepo.js';

const text = (a: string, b: string) => `top\n${a}\nmiddle\n1\n2\n3\n${b}\nend\n`;

function stopped(how = ['merge', '-q', 'side']) {
  const r = tempRepo();
  const commit = (body: string) => {
    write(r.dir, 'a.txt', body);
    r.sh(['add', '.']);
    r.sh(['commit', '-q', '-m', 'c']);
  };
  commit(text('one', 'two'));
  r.sh(['checkout', '-q', '-b', 'side']);
  commit(text('one theirs', 'two theirs'));
  r.sh(['checkout', '-q', 'main']);
  commit(text('one ours', 'two ours'));
  expect(() => r.sh(how)).toThrow();
  return r;
}
const read = (dir: string) => readFileSync(path.join(dir, 'a.txt'), 'utf8');
const open = (dir: string) => route<ConflictFile>(dir, 'conflict', { path: 'a.txt' });
const finish = (dir: string) => post(dir, 'merge-continue', { places: true });

it('writes the side chosen for each place and finishes the merge', async () => {
  const r = stopped();
  const { hash, ours, theirs } = await open(r.dir);
  expect([ours, theirs]).toEqual(['main', 'side']);
  await post(r.dir, 'pick-side', { path: 'a.txt', hash, place: 0, side: 'ours' });
  await post(r.dir, 'pick-side', { path: 'a.txt', hash, place: 0, side: 'both' });
  await post(r.dir, 'pick-side', { path: 'a.txt', hash, place: 1, side: 'theirs' });
  await finish(r.dir);
  expect(read(r.dir)).toBe(text('one ours\none theirs', 'two theirs'));
  expect(r.sh(['log', '-1', '--format=%P']).split(' ')).toHaveLength(2);
});

it('writes nothing while a place has no choice', async () => {
  const r = stopped();
  const before = read(r.dir);
  const { hash } = await open(r.dir);
  await post(r.dir, 'pick-side', { path: 'a.txt', hash, place: 0, side: 'ours' });
  await expect(finish(r.dir)).rejects.toThrow('Choose for every place of a.txt first');
  expect(read(r.dir)).toBe(before);
  expect((await route<ConflictState>(r.dir, 'conflicts')).files).toEqual([{ path: 'a.txt', places: 2, left: 1 }]);
});

it('drops the choices for a file that changed since', async () => {
  const r = stopped();
  const { hash } = await open(r.dir);
  await post(r.dir, 'pick-side', { path: 'a.txt', hash, side: 'ours' });
  const edited = read(r.dir).replace('middle', 'edited by hand');
  write(r.dir, 'a.txt', edited);
  await expect(finish(r.dir)).rejects.toThrow('a.txt changed since you chose');
  await expect(post(r.dir, 'pick-side', { path: 'a.txt', hash, side: 'ours' })).rejects.toThrow(
    'changed since you opened',
  );
  expect(read(r.dir)).toBe(edited);
});

it('offers no sides in a rebase, which swaps them', async () => {
  const r = stopped(['rebase', '-q', 'side']);
  await expect(open(r.dir)).rejects.toThrow('Only the places of a merge');
});
