import { expect, test } from 'vitest';
import { middleTruncate } from './middle-ellipsis.ts';

test('a long line keeps both ends around an ellipsis in the middle', () => {
  expect(middleTruncate('app/src/main/LinkState.kt', 100)).toBe('app/src/main/LinkState.kt');
  expect(middleTruncate('app/src/main/LinkState.kt', 13)).toBe('app/sr…ate.kt');
  expect(middleTruncate('abcdef', 1)).toBe('…');
});
