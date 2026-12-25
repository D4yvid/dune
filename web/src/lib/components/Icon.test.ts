import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import Icon from './Icon.svelte';
import { snapIconSize } from './pixel-grid.svelte';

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

test('defaults to 12px, which is 24px at 1x (one device pixel per icon pixel)', () => {
  const { container } = render(Icon, { name: 'server' });

  expect(container.querySelector('svg')).toHaveAttribute('width', '24');
  expect(snapIconSize(12, 2)).toBe(12);
});

test('takes a pixel target and snaps it to the 24px grid', () => {
  const { container } = render(Icon, { name: 'server', size: 40 });

  expect(container.querySelector('svg')).toHaveAttribute('height', '48');
});

test('draws the icon paths', () => {
  const { container } = render(Icon, { name: 'cpu' });

  expect(container.querySelector('svg path')).not.toBeNull();
});

test('snap off keeps the exact pixel size', () => {
  const { container } = render(Icon, { name: 'server', size: 18, snap: false });

  expect(container.querySelector('svg')).toHaveAttribute('width', '18');
});
