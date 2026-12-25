import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import LimitRow from './LimitRow.svelte';

test('closed it shows the 5-hour use; open, every limit and when each resets', async () => {
  render(LimitRow, {
    name: 'Claude Code',
    logo: '/brands/agents/claude-code.svg',
    session: { pct: 42, resets: 'in 2h' },
    week: { pct: 18, resets: 'in 3d' },
  });

  expect(screen.getByText('42%')).toBeInTheDocument();
  expect(screen.queryByRole('meter')).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: /Claude Code/ }));
  expect(screen.getByRole('meter', { name: 'Claude Code 5h' })).toHaveAttribute(
    'aria-valuenow',
    '42',
  );

  expect(screen.getByRole('meter', { name: 'Claude Code week' })).toHaveAttribute(
    'aria-valuenow',
    '18',
  );

  expect(screen.getByText('5h resets in 2h · week in 3d')).toBeInTheDocument();
});
