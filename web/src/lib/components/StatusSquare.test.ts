import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import StatusSquare from './StatusSquare.svelte';

test.each([
  ['working', 'working'],
  ['idle', 'idle'],
  ['waiting_owner', 'waiting on you'],
  ['error', 'error'],
  ['offline', 'offline'],
] as const)('%s reads as "%s"', (status, label) => {
  render(StatusSquare, { status });
  const square = screen.getByRole('img', { name: label });

  expect(square).toHaveAttribute('data-status', status);
});
