import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';

const goto = vi.fn();
vi.mock('$app/navigation', () => ({ goto }));

test('the demo password signs in and, the first time, opens onboarding', async () => {
  const { default: Page } = await import('./+page.svelte');
  const user = userEvent.setup();
  render(Page);

  await user.type(screen.getByLabelText('Password'), 'dune-demo{Enter}');

  await vi.waitFor(() => expect(goto).toHaveBeenCalledWith('/onboarding', { replaceState: true }));
});

test('a wrong password stays on the page and says so', async () => {
  const { default: Page } = await import('./+page.svelte');
  const user = userEvent.setup();
  render(Page);

  await user.type(screen.getByLabelText('Password'), 'nope{Enter}');

  expect(await screen.findByRole('alert')).toHaveTextContent('Wrong password.');
});
