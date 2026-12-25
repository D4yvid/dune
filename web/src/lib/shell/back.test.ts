import { expect, test } from 'vitest';
import { backTarget } from './back';

test('with in-app history, back is the browser back', () => {
  expect(backTarget(true, '/(app)/c/[id]')).toBe('history');
});

test.each([
  ['/(app)/c/[id]', '/'],
  ['/(app)/p/[project]', '/'],
  ['/(app)/settings/[section]', '/settings'],
  [null, '/'],
])('landing straight on %s, back goes to %s', (route, parent) => {
  expect(backTarget(false, route)).toBe(parent);
});
