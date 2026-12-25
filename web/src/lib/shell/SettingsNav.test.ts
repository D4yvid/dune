import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import SettingsNav from './SettingsNav.svelte';

test('a tree of categories with their pages; the open page is marked', () => {
  render(SettingsNav, { activePath: '/settings/about' });

  expect(screen.getByRole('link', { name: /Account/ })).toHaveAttribute(
    'href',
    '/settings/account',
  );

  expect(screen.getByRole('link', { name: /About/ })).toHaveAttribute('aria-current', 'page');
  expect(screen.getByRole('link', { name: /Add machine/ })).toHaveAttribute(
    'href',
    '/settings/machines/new',
  );

  expect(screen.getByRole('link', { name: 'Back to Home' })).toHaveAttribute('href', '/');
});
