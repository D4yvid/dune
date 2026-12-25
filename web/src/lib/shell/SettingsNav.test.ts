import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import SettingsNav from './SettingsNav.svelte';

test('links each section and marks the active one', () => {
  render(SettingsNav, { activeId: 'about' });

  expect(screen.getByRole('link', { name: /Account/ })).toHaveAttribute(
    'href',
    '/settings/account',
  );

  expect(screen.getByRole('link', { name: /About/ })).toHaveAttribute('aria-current', 'page');
  expect(screen.getAllByRole('link')).toHaveLength(6);
});
