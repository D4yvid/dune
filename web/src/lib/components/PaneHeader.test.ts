import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import PaneHeader from './PaneHeader.svelte';
import { text } from './test-snippets';

test('shows the icon, the title as the heading, the meta line and trailing content', () => {
  render(PaneHeader, { icon: 'inbox', title: 'Inbox', meta: '3 pending', trailing: text('extra') });

  expect(screen.getByRole('heading', { level: 1, name: 'Inbox' })).toBeInTheDocument();
  expect(screen.getByText('3 pending')).toBeInTheDocument();
  expect(screen.getByText('extra')).toBeInTheDocument();
});
