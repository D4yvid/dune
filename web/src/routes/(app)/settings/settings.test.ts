import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test, vi } from 'vitest';

const goto = vi.fn();
vi.mock('$app/navigation', () => ({ goto }));
vi.mock('$app/env', () => ({ version: '1798159000000', browser: true }));

beforeEach(() => {
  localStorage.clear();
  goto.mockClear();
});

const sectionPage = async (id: string) => {
  const { default: Page } = await import('./[section]/+page.svelte');

  return render(Page, { data: { section: id } });
};

test('wide /settings goes to Account', async () => {
  const { default: Page } = await import('./+page.svelte');
  render(Page);

  expect(goto).toHaveBeenCalledWith('/settings/account', { replaceState: true });
});

test('Account signs out to the login', async () => {
  const { auth } = await import('#lib/adapters/index.ts');
  await auth.login('dune-demo');
  await sectionPage('account');

  expect(screen.getByRole('heading', { name: 'Account' })).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Sign out' }));

  expect(auth.signedIn()).toBe(false);
  expect(goto).toHaveBeenCalledWith('/login', { replaceState: true });
});

test('About shows the build', async () => {
  await sectionPage('about');

  expect(screen.getByText('Build 1798159000000')).toBeInTheDocument();
});

test('Agents says Coming soon', async () => {
  await sectionPage('agents');

  expect(screen.getByRole('heading', { name: 'Agents' })).toBeInTheDocument();
  expect(screen.getByText('Coming soon.')).toBeInTheDocument();
});

test('an unknown section offers the way back', async () => {
  await sectionPage('nope');

  expect(screen.getByText('No such section')).toBeInTheDocument();
  expect(screen.getByRole('link', { name: 'All settings' })).toHaveAttribute('href', '/settings');
});
