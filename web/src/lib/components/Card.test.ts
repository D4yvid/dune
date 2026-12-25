import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import Card from './Card.svelte';
import { text } from './test-snippets';

test('is a static block without a click handler', () => {
  const { container } = render(Card, { children: text('Plan v2 ready') });

  expect(screen.queryByRole('button')).toBeNull();
  expect(container.querySelector('.card')).toHaveAttribute('data-accent', 'none');
});

test('is a button with a click handler', async () => {
  const onclick = vi.fn();
  render(Card, { accent: 'warn', onclick, children: text('Plan v2 ready') });
  const card = screen.getByRole('button', { name: 'Plan v2 ready' });
  await userEvent.click(card);

  expect(onclick).toHaveBeenCalledOnce();
  expect(card).toHaveAttribute('data-accent', 'warn');
});
