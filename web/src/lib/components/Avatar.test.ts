import { fireEvent, render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import Avatar from './Avatar.svelte';

test('without a picture it draws the identicon, named after the agent', () => {
  const { container } = render(Avatar, { name: 'Tony' });

  expect(screen.getByRole('img', { name: 'Tony' })).toBeInTheDocument();
  expect(container.querySelector('canvas')).not.toBeNull();
});

test('with a picture it shows the image', () => {
  render(Avatar, { name: 'Pearl', src: '/pictures/pearl.png' });

  expect(screen.getByRole('img', { name: 'Pearl' })).toHaveAttribute('src', '/pictures/pearl.png');
});

test('a picture that fails to load falls back to the identicon', async () => {
  const { container } = render(Avatar, { name: 'Pearl', src: '/broken.png' });
  const img = container.querySelector('img');

  if (!img) throw new Error('no img');

  await fireEvent.error(img);

  expect(container.querySelector('img')).toBeNull();
  expect(container.querySelector('canvas')).not.toBeNull();
  expect(screen.getByRole('img', { name: 'Pearl' })).toBeInTheDocument();
});

test('shows the status square when given a status', () => {
  render(Avatar, { name: 'Mark', status: 'working' });

  expect(screen.getByRole('img', { name: 'working' })).toBeInTheDocument();
});

test('snaps its box so each identicon pixel covers whole device pixels', () => {
  const { container } = render(Avatar, { name: 'Leo', size: 28 });

  expect(container.querySelector('.avatar')).toHaveStyle({ width: '32px', height: '32px' });
});
