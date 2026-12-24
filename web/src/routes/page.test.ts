import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import Page from './+page.svelte';

test('home page shows the dune heading', () => {
  render(Page);

  expect(screen.getByRole('heading', { name: 'dune' })).toBeInTheDocument();
});
