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

  expect(await screen.findByText(/Install the agents/)).toBeTruthy();
  expect(document.querySelector('.body')).toHaveAttribute('data-align', 'center');
  await user.click(screen.getByRole('button', { name: 'Continue' }));
  await vi.waitFor(() => expect(document.querySelectorAll('.body')).toHaveLength(1));
  expect(document.querySelector('.body')).toHaveAttribute('data-align', 'start');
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

test('a failed install offers Retry, and retrying installs it', async () => {
  const { setup } = await import('#lib/adapters/index.ts');
  const install = vi
    .spyOn(setup, 'install')
    .mockImplementationOnce(async (_id, onProgress) => {
      onProgress(30);

      return 'failed';
    })
    .mockImplementationOnce(async (_id, onProgress) => {
      onProgress(100);

      return 'installed';
    });

  const user = userEvent.setup();
  await open();

  await user.click(await screen.findByRole('button', { name: 'Install Codex' }));
  await user.click(await screen.findByRole('button', { name: 'Retry installing Codex' }));

  const card = screen.getByRole('heading', { name: 'Codex' }).closest('article');
  expect(await within(card as HTMLElement).findByText('Installed')).toBeInTheDocument();
  expect(install).toHaveBeenCalledTimes(2);
  install.mockRestore();
});

test('an install that was running when the page reloaded picks up again', async () => {
  vi.useFakeTimers();
  const { setup } = await import('#lib/adapters/index.ts');
  setup.save({ ...setup.state(), installing: ['codex'] });
  await open();

  await vi.advanceTimersByTimeAsync(300);
  expect(screen.getByRole('progressbar', { name: 'Installing Codex' })).toBeInTheDocument();
  await vi.runAllTimersAsync();
  expect(setup.state().installed).toContain('codex');
});

test('the summary has a way back to change choices', async () => {
  const user = userEvent.setup();
  await open();
  for (let i = 0; i < 3; i++)
    await user.click(await screen.findByRole('button', { name: 'Continue' }));

  await user.click(screen.getByRole('button', { name: 'Back' }));

  expect(screen.getByRole('heading', { name: 'Which languages do you use?' })).toBeInTheDocument();
});

test('an owner who finished onboarding is sent home', async () => {
  const { setup } = await import('#lib/adapters/index.ts');
  setup.save({ ...setup.state(), done: true });
  await open();

  expect(goto).toHaveBeenCalledWith('/', { replaceState: true });
});

test('a search field filters the tools by name or description', async () => {
  const user = userEvent.setup();
  await open();
  await user.click(await screen.findByRole('button', { name: 'Continue' }));
  await vi.waitFor(() => expect(document.querySelectorAll('.body')).toHaveLength(1));

  await user.type(screen.getByRole('searchbox', { name: 'Search tools' }), 'containers');
  expect(screen.getByRole('checkbox', { name: 'Docker' })).toBeInTheDocument();
  expect(screen.queryByRole('checkbox', { name: 'GitHub CLI' })).toBeNull();

  await user.clear(screen.getByRole('searchbox', { name: 'Search tools' }));
  await user.type(screen.getByRole('searchbox', { name: 'Search tools' }), 'zzz');
  expect(screen.getByText('No tools match "zzz".')).toBeInTheDocument();
});

test('the page never grows past the screen: only the step body scrolls', async () => {
  const { readFileSync } = await import('node:fs');
  const page = readFileSync('src/routes/onboarding/+page.svelte', 'utf8');
  const choice = readFileSync('src/lib/onboarding/steps/ChoiceStep.svelte', 'utf8');

  expect(page).toMatch(/\.page \{[^}]*position: fixed;\s*inset: 0/);
  expect(page).toMatch(/\.stage \{[^}]*overflow: hidden/);
  expect(choice).toMatch(/\.list \{[^}]*overflow-y: auto/);
});

test('the summary step is centered too', async () => {
  const user = userEvent.setup();
  await open();
  for (let i = 0; i < 3; i++) {
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await vi.waitFor(() => expect(document.querySelectorAll('.body')).toHaveLength(1));
  }

  expect(document.querySelector('.body')).toHaveAttribute('data-align', 'center');
});

test('changing step moves focus to the new title, so it is announced', async () => {
  const user = userEvent.setup();
  await open();
  await user.click(await screen.findByRole('button', { name: 'Continue' }));

  await vi.waitFor(() =>
    expect(document.activeElement).toBe(
      screen.getByRole('heading', { level: 1, name: 'Which tools do you use?' }),
    ),
  );
});
