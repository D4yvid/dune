import { expect, test } from 'vitest';
import { navHistory } from './nav-history.svelte.ts';

const at = (index: number) => history.replaceState({ 'sveltekit:history': index }, '');

test('back once a page is behind; forward only after going back; a new page drops the ones ahead', () => {
  at(4);
  navHistory.track('enter');
  expect([navHistory.canBack, navHistory.canForward]).toEqual([false, false]);

  at(5);
  navHistory.track('link');
  at(6);
  navHistory.track('link');
  expect([navHistory.canBack, navHistory.canForward]).toEqual([true, false]);

  at(5);
  navHistory.track('popstate');
  expect([navHistory.canBack, navHistory.canForward]).toEqual([true, true]);

  at(6);
  navHistory.track('goto');
  expect(navHistory.canForward).toBe(false);

  at(4);
  navHistory.track('popstate');
  expect([navHistory.canBack, navHistory.canForward]).toEqual([false, true]);
});
