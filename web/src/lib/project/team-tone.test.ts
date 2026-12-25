import { expect, test } from 'vitest';
import { teamTone } from './team-tone.ts';

test('each kind of team gets its own tone, and unknown ones a neutral one', () => {
  expect(teamTone('users')).toBe('purple');
  expect(teamTone('code')).toBe('blue');
  expect(teamTone('shield')).toBe('green');
  expect(teamTone('anything-else')).toBe('aqua');
});
