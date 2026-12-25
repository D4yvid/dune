import { expect, test } from 'vitest';
import type { Conversation } from './conversations';
import { groupByDate } from './date-groups';

const now = new Date(2026, 11, 24, 15, 0).getTime();
const at = (days: number, hour = 10) => new Date(2026, 11, 24 - days, hour).getTime();
const conv = (id: string, createdAt: number): Conversation => ({
  id,
  title: id,
  agent: 'codex',
  createdAt,
});

test('splits into Today, Yesterday, Previous 7 days and Older by local calendar day', () => {
  const groups = groupByDate(
    [
      conv('a', at(0, 1)),
      conv('b', at(1, 23)),
      conv('c', at(3)),
      conv('d', at(7)),
      conv('e', at(8)),
    ],
    now,
  );

  expect(groups.map((g) => [g.label, g.items.map((i) => i.id)])).toEqual([
    ['Today', ['a']],
    ['Yesterday', ['b']],
    ['Previous 7 days', ['c', 'd']],
    ['Older', ['e']],
  ]);
});

test('leaves out empty groups', () => {
  expect(groupByDate([conv('e', at(30))], now).map((g) => g.label)).toEqual(['Older']);
  expect(groupByDate([], now)).toEqual([]);
});
