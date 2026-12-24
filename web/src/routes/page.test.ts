import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test, vi } from 'vitest';

const goto = vi.fn();
vi.mock('$app/navigation', () => ({ goto }));

beforeEach(() => {
  localStorage.clear();
  goto.mockClear();
});

test('without a session, home sends you to sign in', async () => {
  const { default: Page } = await import('./+page.svelte');
  render(Page);

  expect(goto).toHaveBeenCalledWith('/login', { replaceState: true });
  expect(screen.queryByRole('heading', { name: 'dune' })).toBeNull();
});

test('signed in before finishing onboarding, home sends you to it', async () => {
  const { auth } = await import('#lib/adapters/index.ts');
  await auth.login('dune-demo');
  const { default: Page } = await import('./+page.svelte');
  render(Page);

  expect(goto).toHaveBeenCalledWith('/onboarding', { replaceState: true });
});

test('signed in, home shows dune and signs out back to the login', async () => {
  const { auth, setup } = await import('#lib/adapters/index.ts');
  await auth.login('dune-demo');
  setup.save({ ...setup.state(), done: true });
  const { default: Page } = await import('./+page.svelte');
  render(Page);

  expect(await screen.findByRole('heading', { name: 'dune' })).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Sign out' }));

  expect(auth.signedIn()).toBe(false);
  expect(goto).toHaveBeenCalledWith('/login', { replaceState: true });
});
