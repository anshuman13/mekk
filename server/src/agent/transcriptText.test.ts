import { describe, expect, it } from 'bun:test';
import { excerptOf } from './transcriptText.js';

describe('excerptOf', () => {
  it('keeps prompts and top-level replies, drops tools and subagents, and cuts to the last 4000 characters', () => {
    const out = excerptOf([
      { id: '1', kind: 'user', text: 'x'.repeat(5000), at: 1 },
      { id: '2', kind: 'tool_result', toolUseId: 't', text: 'noise', isError: false, at: 2 },
      { id: '3', kind: 'assistant', text: 'sub noise', streaming: false, at: 3, parent: 't' },
      { id: '4', kind: 'assistant', text: 'Done, merged.', streaming: false, at: 4 },
    ]);
    expect(out.length).toBe(4000);
    expect(out.endsWith('\nAssistant: Done, merged.')).toBe(true);
    expect(out).not.toContain('noise');
  });
});
