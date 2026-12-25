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
  expect(screen.getByRole('button')).toHaveAttribute('aria-current', 'true');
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

test('with href it is a link to it', () => {
  render(ServerIcon, { label: 'dune', href: '/p/dune' });

  expect(screen.getByRole('link', { name: 'dune' })).toHaveAttribute('href', '/p/dune');
});

test('the settings variant shows the gear and its label', () => {
  const { container } = render(ServerIcon, {
    label: 'Settings',
    variant: 'settings',
    href: '/settings',
  });

  expect(screen.getByRole('link', { name: 'Settings' })).toBeInTheDocument();
  expect(container.querySelector('svg.icon')).not.toBeNull();
});
