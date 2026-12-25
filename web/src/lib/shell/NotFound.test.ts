import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import NotFound from './NotFound.svelte';

test('names what is missing and links the way back', () => {
  render(NotFound, { title: 'Doc not found', href: '/p/dune', label: 'Back to dune' });

  expect(screen.getByRole('heading', { level: 1, name: 'Doc not found' })).toBeInTheDocument();
  expect(screen.getByRole('link', { name: 'Back to dune' })).toHaveAttribute('href', '/p/dune');
});
