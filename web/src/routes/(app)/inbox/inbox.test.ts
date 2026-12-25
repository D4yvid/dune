import { render, screen } from '@testing-library/svelte';
import { beforeEach, expect, test } from 'vitest';

beforeEach(() => localStorage.clear());

test('the Home inbox is a pushed level across all projects', async () => {
  const { load } = await import('./+page.ts');
  const { default: Page } = await import('./+page.svelte');

  expect(load()).toEqual({ pushed: true });
  render(Page);
  expect(screen.getByText('3 pending · across all projects')).toBeInTheDocument();
});
