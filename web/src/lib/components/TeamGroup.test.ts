import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import TeamGroup from './TeamGroup.svelte';
import { text } from './test-snippets';

test('toggles aria-expanded and hides its members', async () => {
  render(TeamGroup, { name: 'Devs', icon: 'code', count: 5, children: text('Tony') });
  const header = screen.getByRole('button', { name: /Devs/ });

  expect(header).toHaveAttribute('aria-expanded', 'true');
  expect(screen.getByText('Tony')).toBeVisible();
  await userEvent.click(header);
  expect(header).toHaveAttribute('aria-expanded', 'false');
  expect(screen.queryByText('Tony')).toBeNull();
  expect(header).toHaveTextContent('5');
});
