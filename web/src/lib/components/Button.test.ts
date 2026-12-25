import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import Button from './Button.svelte';
import { text } from './test-snippets';

test('is a plain button by default', () => {
  render(Button, { children: text('Open') });
  const button = screen.getByRole('button', { name: 'Open' });

  expect(button).toHaveAttribute('type', 'button');
  expect(button).toHaveAttribute('data-variant', 'default');
});

test('runs its click handler', async () => {
  const onclick = vi.fn();
  render(Button, { onclick, children: text('Approve') });
  await userEvent.click(screen.getByRole('button', { name: 'Approve' }));

  expect(onclick).toHaveBeenCalledOnce();
});

test('does not run its click handler when disabled', async () => {
  const onclick = vi.fn();
  render(Button, { onclick, disabled: true, children: text('Approve') });
  await userEvent.click(screen.getByRole('button', { name: 'Approve' }));

  expect(onclick).not.toHaveBeenCalled();
});

test('is a link when it has an href', () => {
  render(Button, { href: '/docs/plan-v2', variant: 'primary', children: text('Open') });
  const link = screen.getByRole('link', { name: 'Open' });

  expect(link).toHaveAttribute('href', '/docs/plan-v2');
  expect(link).toHaveAttribute('data-variant', 'primary');
});

test('accepts a submit type', () => {
  render(Button, { type: 'submit', children: text('Send') });

  expect(screen.getByRole('button', { name: 'Send' })).toHaveAttribute('type', 'submit');
});
