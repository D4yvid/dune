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

test('snaps to whole device pixels: the default text size is 24px at 1x', () => {
  const { container } = render(Icon, { name: 'server' });

  expect(container.querySelector('svg')).toHaveAttribute('width', '24');
});

test('takes a pixel target and snaps it to the 24px grid', () => {
  const { container } = render(Icon, { name: 'server', size: 40 });

  expect(container.querySelector('svg')).toHaveAttribute('height', '48');
});

test('draws the icon paths', () => {
  const { container } = render(Icon, { name: 'cpu' });

  expect(container.querySelector('svg path')).not.toBeNull();
});
