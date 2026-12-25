import { expect, test } from 'vitest';
import { railActive } from './active';

test.each([
  ['/(app)', {}, 'home'],
  ['/(app)/new-chat', {}, 'home'],
  ['/(app)/c/[id]', { id: 'x' }, 'home'],
  ['/(app)/settings', {}, 'settings'],
  ['/(app)/settings/[section]', { section: 'about' }, 'settings'],
  ['/(app)/p/[project]', { project: 'dune' }, 'dune'],
  ['/(app)/new', {}, 'new'],
  ['/(app)/open', {}, null],
  [null, {}, null],
])('%s is %s in the rail', (route, params, expected) => {
  expect(railActive(route, params)).toBe(expected);
});
