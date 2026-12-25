import { expect, test } from 'vitest';
import { routeStack } from './route-stack.svelte.ts';

test('forward steps push levels with a still copy below; back pops them; a sidebar page clears them', () => {
  const stack = routeStack();
  const page = document.createElement('main');

  page.textContent = 'channel';
  stack.arrive(true, 'link');
  expect(stack.levels.map((l) => l.id)).toEqual(['center']);

  stack.keep(page);
  stack.arrive(true, 'link');
  expect(stack.levels).toHaveLength(2);
  expect(stack.levels[0]?.still?.textContent).toBe('channel');
  expect(stack.levels[1]?.still).toBeNull();

  stack.arrive(true, 'popstate', -1);
  expect(stack.levels.map((l) => [l.id, l.still])).toEqual([['center', null]]);

  stack.arrive(false, 'link');
  expect(stack.levels).toEqual([]);
});

test('the side column is a level: a page opened from it keeps its copy, and back returns to it live', () => {
  const stack = routeStack();
  const page = document.createElement('main');
  const side = document.createElement('div');

  page.textContent = 'channel';
  side.textContent = 'team';
  stack.arrive(true, 'link');
  stack.openAside();
  stack.openAside();
  expect(stack.levels.map((l) => Boolean(l.aside))).toEqual([false, true]);

  stack.keep(side, page);
  stack.arrive(true, 'link');
  expect(stack.levels.map((l) => l.still?.textContent ?? null)).toEqual(['channel', 'team', null]);

  stack.arrive(true, 'popstate', -1);
  expect(stack.levels.map((l) => [Boolean(l.aside), l.still])).toEqual([
    [false, null],
    [true, null],
  ]);

  stack.closeAside();
  expect(stack.levels).toHaveLength(1);
});
