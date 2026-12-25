import { expect, test } from 'vitest';
import { pickerAgents } from './agents';

test('installed agents in catalog order', () => {
  expect(pickerAgents(['antigravity', 'claude-code']).map((a) => a.id)).toEqual([
    'claude-code',
    'antigravity',
  ]);
});

test('none installed gives all, Claude Code first', () => {
  expect(pickerAgents([]).map((a) => a.id)).toEqual(['claude-code', 'codex', 'antigravity']);
});
