import { expect, test } from 'vitest';
import { engineId, modelsOf } from './engines.ts';

test('models follow the engine, whichever name the engine goes by', () => {
  expect(engineId('claude')).toBe('claude-code');
  expect(modelsOf('claude')).toEqual(['opus', 'sonnet', 'haiku']);
  expect(modelsOf('codex')).toEqual(['gpt', 'gpt-mini']);
  expect(modelsOf('kimi')).toEqual([]);
});
