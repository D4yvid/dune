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

test('draws the team icon at 12px in a square of its tone', () => {
  const { container } = render(TeamGroup, {
    name: 'Quality',
    icon: 'shield',
    tone: 'green',
    count: 3,
    children: text('Saul'),
  });

  const badge = container.querySelector('.badge');

  expect(badge).toHaveAttribute('data-hue', 'green');
  expect(badge?.querySelector('svg')).toHaveAttribute('width', '12');
});

test('the chevron sits last, right of the count', () => {
  const { container } = render(TeamGroup, {
    name: 'Devs',
    icon: 'code',
    count: 5,
    children: text('Tony'),
  });

  expect(container.querySelector('.head')?.lastElementChild).toHaveClass('chevron');
});

test('members hang off an indent guide', () => {
  const { container } = render(TeamGroup, {
    name: 'Devs',
    icon: 'code',
    count: 5,
    children: text('Tony'),
  });

  expect(container.querySelector('.members')).toHaveClass('guide');
});
