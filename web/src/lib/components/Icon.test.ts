import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import Icon from './Icon.svelte';

test('is hidden from assistive tech by default', () => {
  const { container } = render(Icon, { name: 'home' });
  const svg = container.querySelector('svg');

  expect(svg).toHaveAttribute('aria-hidden', 'true');
  expect(screen.queryByRole('img')).toBeNull();
});

test('is an image named by its label when labelled', () => {
  render(Icon, { name: 'inbox', label: 'Inbox' });

  expect(screen.getByRole('img', { name: 'Inbox' })).toBeInTheDocument();
});

test('renders at the requested pixel size, 16 by default', () => {
  const { container, rerender } = render(Icon, { name: 'server' });

  expect(container.querySelector('svg')).toHaveAttribute('width', '16');
  rerender({ name: 'server', size: 24 });
  expect(container.querySelector('svg')).toHaveAttribute('height', '24');
});

test('draws the icon paths', () => {
  const { container } = render(Icon, { name: 'cpu' });

  expect(container.querySelector('svg path')).not.toBeNull();
});
