import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

const goto = vi.fn();
vi.mock('$app/navigation', () => ({ goto }));

beforeEach(async () => {
  localStorage.clear();
  goto.mockClear();
  const { auth } = await import('#lib/adapters/index.ts');
  await auth.login('dune-demo');
});

afterEach(() => vi.useRealTimers());

async function open() {
  const { default: Page } = await import('./+page.svelte');

  return render(Page);
}

test('walks Agents, Tools, Languages and Done with Continue, Back and Skip', async () => {
  const user = userEvent.setup();
  await open();

  expect(
    await screen.findByRole('heading', { name: 'Which agents do you use?' }),
  ).toBeInTheDocument();

  await user.click(screen.getByRole('button', { name: 'Continue' }));
  expect(screen.getByRole('heading', { name: 'Which tools do you use?' })).toBeInTheDocument();
  await user.click(screen.getByRole('button', { name: 'Back' }));
  expect(screen.getByRole('heading', { name: 'Which agents do you use?' })).toBeInTheDocument();
  await user.click(screen.getByRole('button', { name: 'Skip' }));
  await user.click(screen.getByRole('button', { name: 'Skip' }));
  expect(screen.getByRole('heading', { name: 'Which languages do you use?' })).toBeInTheDocument();
  await user.click(screen.getByRole('button', { name: 'Continue' }));
  expect(screen.getByRole('heading', { name: "You're set" })).toBeInTheDocument();
});

test('the agents step centers its content; the list steps do not', async () => {
  const user = userEvent.setup();
  await open();

  expect(await screen.findByRole('main')).toHaveAttribute('data-align', 'center');
  await user.click(screen.getByRole('button', { name: 'Continue' }));
  expect(screen.getByRole('main')).toHaveAttribute('data-align', 'start');
});

test('agents are a grid of cards that install with progress', async () => {
  vi.useFakeTimers();
  const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
  await open();

  await user.click(await screen.findByRole('button', { name: 'Install Codex' }));
  await vi.advanceTimersByTimeAsync(400);
  expect(screen.getByRole('progressbar', { name: 'Installing Codex' })).toBeInTheDocument();
  await vi.runAllTimersAsync();

  const card = screen.getByRole('heading', { name: 'Codex' }).closest('article');
  expect(within(card as HTMLElement).getByText('Installed')).toBeInTheDocument();
});

test('a tool preset checks its tools, and choices survive a reload', async () => {
  const user = userEvent.setup();
  const first = await open();
  await user.click(await screen.findByRole('button', { name: 'Continue' }));

  await user.click(screen.getByRole('button', { name: /^Kubernetes/ }));
  expect(screen.getByRole('checkbox', { name: 'kubectl' })).toBeChecked();
  expect(screen.getByRole('checkbox', { name: 'Helm' })).toBeChecked();
  await user.click(screen.getByRole('checkbox', { name: 'GitHub CLI' }));

  first.unmount();
  await open();

  expect(
    await screen.findByRole('heading', { name: 'Which tools do you use?' }),
  ).toBeInTheDocument();

  expect(screen.getByRole('checkbox', { name: 'GitHub CLI' })).toBeChecked();
  expect(screen.getByRole('button', { name: /^Kubernetes/ })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
});

test('finishing marks onboarding done and opens dune', async () => {
  const user = userEvent.setup();
  await open();
  for (let i = 0; i < 3; i++)
    await user.click(await screen.findByRole('button', { name: 'Continue' }));

  await user.click(screen.getByRole('button', { name: 'Open dune' }));

  const { setup } = await import('#lib/adapters/index.ts');
  expect(setup.state().done).toBe(true);
  expect(goto).toHaveBeenCalledWith('/', { replaceState: true });
});

test('signed out, onboarding sends you to sign in', async () => {
  const { auth } = await import('#lib/adapters/index.ts');
  await auth.signOut();
  await open();

  expect(goto).toHaveBeenCalledWith('/login', { replaceState: true });
});
