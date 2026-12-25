import { expect, test, vi } from 'vitest';
import { navHistory } from './nav-history.svelte.ts';

const visit = (historyIndex: number, type: string, path: string) => {
  history.replaceState({ 'sveltekit:metadata': { historyIndex } }, '');
  navHistory.track(type, path, path);
};

test('back stays in the project: it skips pages of other projects, latest first', () => {
  const go = vi.spyOn(history, 'go').mockImplementation(() => {});

  visit(1, 'enter', '/p/a/c/one');
  visit(2, 'link', '/p/b/inbox');
  visit(3, 'link', '/p/a/w/CLUB-1');
  visit(4, 'link', '/p/a/t/source');

  expect(navHistory.behind('a').map((v) => v.path)).toEqual(['/p/a/w/CLUB-1', '/p/a/c/one']);
  expect(navHistory.behind('b').map((v) => v.path)).toEqual(['/p/b/inbox']);
  expect(navHistory.behind('c')).toEqual([]);

  navHistory.back('a');
  expect(go).toHaveBeenCalledWith(-1);
  navHistory.go(navHistory.behind('a')[1] ?? { index: 0, path: '', label: '', project: null });
  expect(go).toHaveBeenLastCalledWith(-3);
  go.mockRestore();
});

test('a new page after going back drops the pages that were ahead', () => {
  visit(1, 'enter', '/p/a/one');
  visit(2, 'link', '/p/a/two');
  visit(1, 'popstate', '/p/a/one');
  visit(2, 'link', '/p/a/three');

  expect(navHistory.behind('a').map((v) => v.path)).toEqual(['/p/a/one']);
});

test('coming back to a project on the page it was on adds no step back to that page', () => {
  visit(1, 'enter', '/p/a/inbox');
  visit(2, 'link', '/p/a/c/one');
  visit(3, 'link', '/p/b/inbox');
  visit(4, 'link', '/p/a/c/one');

  expect(navHistory.behind('a').map((v) => v.path)).toEqual(['/p/a/inbox']);
});
