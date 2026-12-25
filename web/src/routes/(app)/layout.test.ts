import { render, screen } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import { beforeEach, expect, test, vi } from 'vitest';

const goto = vi.fn();
vi.mock('$app/navigation', () => ({
  goto,
  afterNavigate: () => {},
  beforeNavigate: () => {},
  pushState: () => {},
}));

vi.mock('$app/state', () => ({
  page: {
    route: { id: '/(app)' },
    params: {},
    data: {},
    state: {},
    url: new URL('http://localhost/'),
  },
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
  expect(screen.getByRole('link', { name: 'Home' })).toHaveAttribute('aria-current', 'true');
  expect(screen.getByRole('link', { name: 'club-device' })).toBeInTheDocument();
  expect(screen.getByRole('navigation', { name: 'Conversations' })).toBeInTheDocument();
});

test('a new conversation shows up in the sidebar at once', async () => {
  const { auth, conversations, setup } = await import('#lib/adapters/index.ts');
  await auth.login('dune-demo');
  setup.save({ ...setup.state(), done: true });
  await open();
  await screen.findByText('child');

  conversations.create('codex', 'Brand new chat');

  expect(await screen.findByRole('link', { name: /Brand new chat/ })).toBeInTheDocument();
});

test('approving clears the project pip in the rail', async () => {
  const { auth, setup, workspace } = await import('#lib/adapters/index.ts');
  await auth.login('dune-demo');
  setup.save({ ...setup.state(), done: true });
  await open();
  const club = await screen.findByRole('link', { name: 'club-device' });
  expect(club.querySelector('.pip')).toHaveTextContent('1');

  workspace.approve('club-m6');

  await vi.waitFor(() => expect(club.querySelector('.pip')).toBeNull());
});

test('a project route shows the project sidebar and the Team column', async () => {
  const { page } = await import('$app/state');
  Object.assign(page, {
    route: { id: '/(app)/p/[project]/c/[thread]' },
    params: { project: 'club-device', thread: 'club-agents' },
  });

  const { auth, setup } = await import('#lib/adapters/index.ts');
  await auth.login('dune-demo');
  setup.save({ ...setup.state(), done: true });
  await open();

  expect(await screen.findByRole('navigation', { name: 'Project' })).toBeInTheDocument();
  expect(screen.getByRole('complementary', { name: 'Team and machines' })).toBeInTheDocument();
  Object.assign(page, { route: { id: '/(app)' }, params: {} });
});

test('outside a project there is no Team column', async () => {
  const { auth, setup } = await import('#lib/adapters/index.ts');
  await auth.login('dune-demo');
  setup.save({ ...setup.state(), done: true });
  await open();

  await screen.findByText('child');
  expect(screen.queryByRole('complementary', { name: 'Team and machines' })).toBeNull();
});
