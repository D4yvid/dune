import { expect, test } from 'vitest';
import { resetIn } from './reset-in.ts';

const MIN = 60_000;

test.each([
  [35 * MIN, 'in 35m'],
  [130 * MIN, 'in 2h'],
  [3 * 24 * 60 * MIN, 'in 3d'],
  [-5 * MIN, 'now'],
])('%d ms ahead reads %s', (ahead, expected) => {
  expect(resetIn(1_000_000 + ahead, 1_000_000)).toBe(expected);
});
