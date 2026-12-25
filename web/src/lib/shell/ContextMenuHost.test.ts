import { fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import ContextMenuHost from './ContextMenuHost.svelte';

beforeEach(() => {
  vi.stubGlobal('matchMedia', (query: string) => ({
    matches: query === '(hover: hover)',
    media: query,
  }));
});

afterEach(() => {
  vi.unstubAllGlobals();
  document.body.replaceChildren();
});

test('a right click opens the app menu in place of the browser one, with what fits the target', async () => {
  render(ContextMenuHost);
  const link = document.createElement('a');

  link.href = '/p/club-device';
  link.textContent = 'club';
  document.body.append(link);

  const event = new MouseEvent('contextmenu', {
    bubbles: true,
    cancelable: true,
    button: 2,
    clientX: 40,
    clientY: 40,
  });

  link.dispatchEvent(event);
  expect(event.defaultPrevented).toBe(true);
  expect(await screen.findByRole('menuitem', { name: 'Copy link' })).toBeInTheDocument();
  expect(screen.getByRole('menuitem', { name: /Reload/ })).toBeInTheDocument();

  const inside = new MouseEvent('contextmenu', { bubbles: true, cancelable: true, button: 2 });

  screen.getByRole('menu').dispatchEvent(inside);
  expect(inside.defaultPrevented).toBe(true);

  await fireEvent.keyDown(screen.getByRole('menu'), { key: 'Escape' });
  expect(screen.queryByRole('menu')).toBeNull();
});

test('a menu a component opened itself is left alone', () => {
  render(ContextMenuHost);
  const target = document.createElement('div');

  target.addEventListener('contextmenu', (e) => e.preventDefault());
  document.body.append(target);
  target.dispatchEvent(
    new MouseEvent('contextmenu', { bubbles: true, cancelable: true, button: 2 }),
  );

  expect(screen.queryByRole('menu')).toBeNull();
});
