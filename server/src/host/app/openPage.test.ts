import { expect, it, vi } from 'bun:test';
import { lookAtPageTool } from '../../agent/tools/lookAtPage.js';

it('is refused in a chat that runs by itself', async () => {
  const look = vi.fn(async () => 'Looked at Board');
  const call = (ctx: object) => lookAtPageTool.handler({}, { host: { lookAtPage: look }, ...ctx } as never);
  const refused = "This chat runs by itself, so it can't look at the page the user has open.";
  expect(await call({ unattended: true })).toBe(refused);
  expect(await call({ host: { lookAtPage: look, task: { kind: 'task' } } })).toBe(refused);
  expect(look).not.toHaveBeenCalled();
  expect(await call({})).toBe('Looked at Board');
});
