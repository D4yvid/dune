import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import Mention from './Mention.svelte';

test('shows the picture and name, with no @', () => {
  const { container } = render(Mention, { agent: 'Tony' });
  const chip = container.querySelector('.mention');

  expect(chip).toHaveTextContent('Tony');
  expect(chip?.textContent).not.toContain('@');
  expect(chip).toHaveAttribute('data-tooltip', 'Tony');
  expect(screen.getByRole('img', { name: 'Tony' })).toBeInTheDocument();
});

test('is not a button without a click handler', () => {
  render(Mention, { agent: 'Tony' });

  expect(screen.queryByRole('button')).toBeNull();
});

test('is a button with a click handler', async () => {
  const onclick = vi.fn();
  render(Mention, { agent: 'Leo', onclick });
  await userEvent.click(screen.getByRole('button', { name: /Leo/ }));

  expect(onclick).toHaveBeenCalledOnce();
});
