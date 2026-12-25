import { expect, test } from 'vitest';
import { navHistory } from './nav-history.svelte.ts';

const at = (historyIndex: number) =>
  history.replaceState({ 'sveltekit:metadata': { historyIndex } }, '');

test('back once a page is behind the one the app opened at', () => {
  at(4);
  navHistory.track();
  expect(navHistory.canBack).toBe(false);

  at(5);
  navHistory.track();
  expect(navHistory.canBack).toBe(true);

  at(4);
  navHistory.track();
  expect(navHistory.canBack).toBe(false);
});
