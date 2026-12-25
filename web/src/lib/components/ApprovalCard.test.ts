import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import ApprovalCard from './ApprovalCard.svelte';

const base = { title: 'plan v2: WA login flow', summary: '4 devs · 4 pentesters\nCEO ok' };

test('pending shows Approve, Open and Comment, and they call back', async () => {
  const onapprove = vi.fn();
  const onopen = vi.fn();
  const oncomment = vi.fn();
  render(ApprovalCard, { ...base, state: 'pending', onapprove, onopen, oncomment });

  await userEvent.click(screen.getByRole('button', { name: 'Approve' }));
  await userEvent.click(screen.getByRole('button', { name: 'Open' }));
  await userEvent.click(screen.getByRole('button', { name: 'Comment' }));

  expect(onapprove).toHaveBeenCalledOnce();
  expect(onopen).toHaveBeenCalledOnce();
  expect(oncomment).toHaveBeenCalledOnce();
  expect(screen.getByText('plan v2: WA login flow')).toBeInTheDocument();
});

test('without onopen there is no Open', () => {
  render(ApprovalCard, { ...base, state: 'pending', onapprove: () => {}, oncomment: () => {} });

  expect(screen.queryByRole('button', { name: 'Open' })).toBeNull();
});

test('approved shows Approved and no buttons', () => {
  render(ApprovalCard, { ...base, state: 'approved', onapprove: () => {}, oncomment: () => {} });

  expect(screen.getByText('Approved')).toBeInTheDocument();
  expect(screen.queryAllByRole('button')).toHaveLength(0);
});
