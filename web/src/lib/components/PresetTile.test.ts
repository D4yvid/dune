import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import PresetTile from './PresetTile.svelte';

test.each([
  ['on', 'true'],
  ['off', 'false'],
  ['mixed', 'mixed'],
] as const)('a preset that is %s is pressed=%s', (state, pressed) => {
  render(PresetTile, { name: 'Kubernetes', count: 3, state, onclick: () => {} });

  expect(screen.getByRole('button', { name: /Kubernetes/ })).toHaveAttribute(
    'aria-pressed',
    pressed,
  );
});

test('shows how many items it holds and toggles on click', async () => {
  const onclick = vi.fn();
  render(PresetTile, { name: 'Kubernetes', count: 3, state: 'off', onclick });

  expect(screen.getByRole('button')).toHaveTextContent('3 items');
  await userEvent.click(screen.getByRole('button'));

  expect(onclick).toHaveBeenCalledOnce();
});
