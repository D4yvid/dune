import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import QuickTile from './QuickTile.svelte';

test('is a link with its icon first, then title and description', () => {
  render(QuickTile, {
    icon: 'folder',
    title: 'Open existing',
    description: 'A folder already in /work',
    href: '/open',
  });

  const link = screen.getByRole('link', { name: /Open existing/ });
  const [first, second] = link.children;

  expect(link).toHaveAttribute('href', '/open');
  expect(first?.querySelector('svg.icon')).not.toBeNull();
  expect(second).toHaveTextContent('Open existing');
  expect(second).toHaveTextContent('A folder already in /work');
});
