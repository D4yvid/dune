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
  const { default: Page } = await import('./[...path]/+page.svelte');

  return render(Page, { data: { path: id } });
};

test('wide /settings goes to Account', async () => {
  const { default: Page } = await import('./+page.svelte');
  render(Page);

  expect(goto).toHaveBeenCalledWith('/settings/account', { replaceState: true });
});

test('narrow /settings stays on the section list', async () => {
  const { viewport } = await import('#lib/shell/viewport.svelte.ts');
  const spy = vi.spyOn(viewport, 'narrow', 'get').mockReturnValue(true);
  const { default: Page } = await import('./+page.svelte');
  render(Page);

  expect(goto).not.toHaveBeenCalled();
  spy.mockRestore();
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

test('a category opens on its pages, as links', async () => {
  await sectionPage('agents');

  expect(screen.getByText('What do you want to do?')).toBeInTheDocument();
  expect(screen.getByRole('link', { name: /Default engine/ })).toHaveAttribute(
    'href',
    '/settings/agents/default',
  );
});

test('Default engine picks the engine the orchestrator runs on', async () => {
  await sectionPage('agents/default');

  expect(screen.getByRole('heading', { name: 'Default engine' })).toBeInTheDocument();
  expect(screen.getByRole('radio', { name: 'Claude Code' })).toBeChecked();
});

test('an unknown section offers the way back', async () => {
  await sectionPage('nope');

  expect(screen.getByText('No such settings page')).toBeInTheDocument();
  expect(screen.getByRole('link', { name: 'All settings' })).toHaveAttribute('href', '/settings');
});
