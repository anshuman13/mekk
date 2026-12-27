import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'bun:test';
import type { GitRevFile } from '../../../../shared/protocol.js';
import { route, tempRepo } from './testRepo.js';

describe('stats, file and compare', () => {
  it('serves an image blob at a revision and refuses text paths and bad revs', async () => {
    const { dir, sh } = tempRepo();
    const png = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 1, 2, 255]);
    writeFileSync(path.join(dir, 'a.png'), png);
    writeFileSync(path.join(dir, 'a.txt'), 'x\n');
    sh(['add', '.']);
    sh(['commit', '-q', '-m', 'add']);
    expect(await route<GitRevFile>(dir, 'file', { rev: 'HEAD', path: 'a.png' })).toMatchObject({ image: true });
    const res = await route<Response>(dir, 'blob', { rev: 'HEAD', path: 'a.png' });
    expect(res.headers.get('content-type')).toBe('image/png');
    expect(Buffer.from(await res.arrayBuffer())).toEqual(png);
    expect((await route<Response>(dir, 'blob', { rev: 'INDEX', path: 'a.png' })).status).toBe(200);
    await expect(route(dir, 'blob', { rev: 'HEAD', path: 'a.txt' })).rejects.toThrow('not an image');
    await expect(route(dir, 'blob', { rev: 'main', path: 'a.png' })).rejects.toThrow('rev');
    await expect(route(dir, 'blob', { rev: 'HEAD^', path: 'a.png' })).rejects.toThrow('no such file');
  });
});
