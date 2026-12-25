import { render, screen, within } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import ConversationList from './ConversationList.svelte';

const now = new Date(2026, 11, 24, 15).getTime();
const conversations = [
  { id: 'a', title: 'Regex for semver tags', agent: 'claude-code', createdAt: now - 3_600_000 },
  { id: 'b', title: 'Compare sandboxes', agent: 'codex', createdAt: now - 86_400_000 },
];

test('groups by date with New chat first', () => {
  render(ConversationList, { conversations, activeId: null, now });
  const links = screen.getAllByRole('link');

  expect(links[0]).toHaveAccessibleName(/New chat/);
  expect(links[0]).toHaveAttribute('href', '/new-chat');
  expect(screen.getByText('Today')).toBeInTheDocument();
  expect(screen.getByText('Yesterday')).toBeInTheDocument();
  expect(screen.getByRole('link', { name: /Regex for semver tags/ })).toHaveAttribute(
    'href',
    '/c/a',
  );
});

test('empty shows No conversations yet', () => {
  render(ConversationList, { conversations: [], activeId: null, now });

  expect(screen.getByText('No conversations yet')).toBeInTheDocument();
});

test('marks the active one', () => {
  render(ConversationList, { conversations, activeId: 'b', now });
  const nav = screen.getByRole('navigation', { name: 'Conversations' });

  expect(within(nav).getByRole('link', { name: /Compare sandboxes/ })).toHaveAttribute(
    'aria-current',
    'page',
  );
});

test('Inbox sits under New chat with its count', () => {
  render(ConversationList, { conversations, activeId: null, now, inbox: 3 });
  const inbox = screen.getByRole('link', { name: /^Inbox/ });

  expect(screen.getAllByRole('link')[1]).toBe(inbox);
  expect(inbox).toHaveAttribute('href', '/inbox');
  expect(within(inbox).getByText('3')).toBeInTheDocument();
});
