import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import StatBar, { clampPct } from './StatBar.svelte';

test.each([
  [-5, 0],
  [140, 100],
  [Number.NaN, 0],
  [71.6, 72],
  [18, 18],
])('clampPct(%d) is %d', (input, expected) => {
  expect(clampPct(input)).toBe(expected);
});

test('is a meter with the clamped value', () => {
  render(StatBar, { value: 140, tone: 'cpu' });
  const meter = screen.getByRole('meter');

  expect(meter).toHaveAttribute('aria-valuenow', '100');
  expect(meter).toHaveAttribute('aria-valuemin', '0');
  expect(meter).toHaveAttribute('aria-valuemax', '100');
  expect(meter).toHaveTextContent('100%');
  expect(meter).toHaveAttribute('data-tone', 'cpu');
});

test('the full form shows the label and a filled track', () => {
  const { container } = render(StatBar, { value: 47, tone: 'mem', label: 'mem' });

  expect(screen.getByRole('meter', { name: 'mem' })).toHaveTextContent('47%');
  expect(container.querySelector('.fill')).toHaveStyle({ width: '47%' });
});

test('the compact form names the resource from its tone', () => {
  render(StatBar, { value: 61, tone: 'disk', compact: true });

  expect(screen.getByRole('meter', { name: 'disk' })).toHaveTextContent('61%');
});
