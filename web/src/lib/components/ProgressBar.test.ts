import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import ProgressBar from './ProgressBar.svelte';

test('is a labelled progressbar with its value', () => {
  render(ProgressBar, { value: 42, label: 'Installing Codex' });
  const bar = screen.getByRole('progressbar', { name: 'Installing Codex' });

  expect(bar).toHaveAttribute('aria-valuenow', '42');
  expect(bar).toHaveAttribute('aria-valuemin', '0');
  expect(bar).toHaveAttribute('aria-valuemax', '100');
});

test.each([
  [-5, '0'],
  [140, '100'],
  [Number.NaN, '0'],
  [33.7, '34'],
])('clamps %d to a whole %s', (value, shown) => {
  render(ProgressBar, { value, label: 'x' });

  expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', shown);
});
