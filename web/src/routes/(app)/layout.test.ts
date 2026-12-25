import { render, screen } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import { beforeEach, expect, test, vi } from 'vitest';

const goto = vi.fn();
vi.mock('$app/navigation', () => ({ goto }));
vi.mock('$app/state', () => ({
  page: { route: { id: '/(app)' }, params: {}, data: {}, url: new URL('http://localhost/') },
}));

beforeEach(() => {
  localStorage.clear();
  goto.mockClear();
});

const child = createRawSnippet(() => ({ render: () => '<p>child</p>' }));

async function open() {
  const { default: Layout } = await import('./+layout.svelte');

  return render(Layout, { children: child });
}

test('without a session you go to sign in', async () => {
  await open();

  expect(goto).toHaveBeenCalledWith('/login', { replaceState: true });
  expect(screen.queryByText('child')).toBeNull();
});

test('before onboarding you go to it', async () => {
  const { auth } = await import('#lib/adapters/index.ts');
  await auth.login('dune-demo');
  await open();

  expect(goto).toHaveBeenCalledWith('/onboarding', { replaceState: true });
});

test('signed in and onboarded, the shell shows the rail and the page', async () => {
  const { auth, setup } = await import('#lib/adapters/index.ts');
  await auth.login('dune-demo');
  setup.save({ ...setup.state(), done: true });
  await open();

  expect(await screen.findByText('child')).toBeInTheDocument();
  expect(screen.getByRole('link', { name: 'Home' })).toHaveAttribute('aria-current', 'page');
  expect(screen.getByRole('link', { name: 'club-device' })).toBeInTheDocument();
});
