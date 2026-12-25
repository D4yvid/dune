import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import LimitRow from './LimitRow.svelte';

test('shows the agent with its 5-hour and weekly use and when each resets', () => {
  render(LimitRow, {
    name: 'Claude Code',
    logo: '/brands/agents/claude-code.svg',
    session: { pct: 42, resets: 'in 2h' },
    week: { pct: 18, resets: 'in 3d' },
  });

  expect(screen.getByText('Claude Code')).toBeInTheDocument();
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
