import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import ServerIcon from './ServerIcon.svelte';

test('is a button named by its label', async () => {
  const onclick = vi.fn();
  render(ServerIcon, { label: 'club-device', onclick });
  await userEvent.click(screen.getByRole('button', { name: /club-device/ }));

  expect(onclick).toHaveBeenCalledOnce();
});

test.each([
  [3, '3'],
  [150, '99+'],
])('shows %i pending as %s', (pending, shown) => {
  const { container } = render(ServerIcon, { label: 'infra', pending });

  expect(container.querySelector('.pip')).toHaveTextContent(shown);
});

test('hides the pip at zero pending', () => {
  const { container } = render(ServerIcon, { label: 'infra', pending: 0 });

  expect(container.querySelector('.pip')).toBeNull();
});

test('shows the working dot and the active state', () => {
  const { container } = render(ServerIcon, { label: 'dune', working: true, active: true });

  expect(container.querySelector('.dot')).not.toBeNull();
  expect(screen.getByRole('button')).toHaveAttribute('aria-current', 'page');
});

test('a project without a picture shows its identicon', () => {
  const { container } = render(ServerIcon, { label: 'dune' });

  expect(container.querySelector('canvas')).not.toBeNull();
});

test('home and add show icons, not identicons', () => {
  const { container } = render(ServerIcon, { label: 'New project', variant: 'add' });

  expect(container.querySelector('canvas')).toBeNull();
  expect(container.querySelector('svg')).not.toBeNull();
});

test('a project avatar never grows past its 44px button', () => {
  const { container } = render(ServerIcon, { variant: 'project', label: 'club-device' });

  expect(container.querySelector('.avatar')).toHaveStyle({ width: '40px', height: '40px' });
});
