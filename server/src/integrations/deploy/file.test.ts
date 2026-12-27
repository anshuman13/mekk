import { describe, expect, it } from 'bun:test';
import { type BadFile, guarded, parseApp } from './file.js';

describe('the deploy file', () => {
  const marks = (text: string) => parseApp(text).envs.map((e) => [e.name, e.defaultBranchOnly]);

  it('reads places in any order, with quotes and comments', () => {
    const quoted =
      'environments: # where it runs\n  - default_branch_only: "true"\n    name: "shop/live"\n  - name: shop/test\nproject: shop\n';
    expect(marks(quoted)).toEqual([
      ['shop/live', true],
      ['shop/test', false],
    ]);
    expect(marks("project: shop\nenvironments:\n  - {name: 'shop/prod', default_branch_only: true}\n")).toEqual([
      ['shop/prod', true],
    ]);
  });

  it('refuses a file it cannot read, with the line', () => {
    const line = (text: string) => {
      try {
        parseApp(text);
      } catch (err) {
        return (err as BadFile).line;
      }
    };
    expect(line('project: shop\nenvironments:\n  - name: "shop/prod\n    default_branch_only: true\n')).toBe(3);
    expect(line('project: shop\nenvironments:\n  - name: shop/prod\n    default_branch_only: maybe\n')).toBe(4);
    expect(line('project: shop\nenvironments:\n  - name:\n')).toBe(3);
  });

  it('knows the guarded place by its mark, else by its own name', () => {
    const of = (...envs: [string, boolean][]) =>
      guarded({ project: 'product', envs: envs.map(([name, defaultBranchOnly]) => ({ name, defaultBranchOnly })) });
    expect([...of(['product/live', false], ['product/test', false])]).toEqual(['product/live']);
    expect([...of(['prod:no', false], ['pre-prod', false], ['nonprod', false], ['product-test', false])]).toEqual([
      'prod:no',
    ]);
    expect([...of(['shop-window', true], ['test', false])]).toEqual(['shop-window']);
    expect([...of(['prod', true], ['staging', true])]).toEqual(['prod']);
  });
});
