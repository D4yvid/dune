import { expect, test } from 'vitest';
import { branchError } from './git.ts';

test('a branch name git would refuse, or one that exists, is refused in words', () => {
  expect(branchError('', [])).toBe('Name the branch.');
  expect(branchError('a..b', [])).toMatch(/Letters/);
  expect(branchError('feature/x/', [])).toMatch(/Letters/);
  expect(branchError('master', ['master'])).toBe('That branch already exists.');
  expect(branchError('feature/settings', ['master'])).toBeNull();
});
