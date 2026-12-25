import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import TooltipHost from './TooltipHost.svelte';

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

test('a title shows as the app tooltip, never the browser one; instant ones show at once', async () => {
  render(TooltipHost);
  document.body.insertAdjacentHTML(
    'beforeend',
    '<button title="Go back"></button><a data-tooltip="club-device" data-tooltip-instant href="#">c</a>',
  );

  const back = document.querySelector('button');
  const rail = document.querySelector('a');

  if (!back || !rail) return;

  await userEvent.hover(back);
  expect(back).not.toHaveAttribute('title');
  expect(back).toHaveAttribute('aria-label', 'Go back');
  expect(await screen.findByRole('tooltip', {}, { timeout: 1500 })).toHaveTextContent('Go back');

  await userEvent.hover(rail);
  expect(await screen.findByRole('tooltip')).toHaveTextContent('club-device');
});
