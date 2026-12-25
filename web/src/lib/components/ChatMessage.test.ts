import { render, screen } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import { expect, test } from 'vitest';
import ChatMessage from './ChatMessage.svelte';
import { text } from './test-snippets';

test('shows name, time and body', () => {
  render(ChatMessage, {
    name: 'Pearl',
    avatar: null,
    time: '16:21',
    children: text('Plan ready.'),
  });

  expect(screen.getByText('Pearl')).toBeInTheDocument();
  expect(screen.getByText('16:21')).toBeInTheDocument();
  expect(screen.getByText('Plan ready.')).toBeInTheDocument();
});

test('the time carries its machine-readable datetime', () => {
  render(ChatMessage, {
    name: 'Pearl',
    avatar: null,
    time: '16:21',
    datetime: '2026-12-24T16:21:00.000Z',
    children: text('x'),
  });

  expect(screen.getByText('16:21')).toHaveAttribute('datetime', '2026-12-24T16:21:00.000Z');
});

test('the picture can be wrapped (hover card) and shows the status square', () => {
  const wrap = createRawSnippet((picture: () => import('svelte').Snippet) => ({
    render: () => '<span data-testid="wrap"></span>',
    setup: () => void picture,
  }));

  const { container } = render(ChatMessage, {
    name: 'Tony',
    avatar: null,
    time: '16:30',
    status: 'working',
    hover: wrap,
    children: text('Found it.'),
  });

  expect(screen.getByTestId('wrap')).toBeInTheDocument();
  expect(container.querySelector('.pic canvas')).toBeNull();
});

test("the author's name takes its team's hue", () => {
  render(ChatMessage, {
    name: 'Tony',
    avatar: null,
    time: '16:30',
    tone: 'blue',
    children: text('Found it.'),
  });

  expect(screen.getByText('Tony')).toHaveAttribute('data-hue', 'blue');
});
