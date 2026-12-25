import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';

beforeEach(() => localStorage.clear());

test('the docs page lists docs by folder and searches titles and text', async () => {
  const { load } = await import('./[project]/d/+page.ts');
  const { default: Page } = await import('./[project]/d/+page.svelte');
  render(Page, { data: load({ params: { project: 'club-device' } }) });

  expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Docs');
  expect(screen.getByRole('heading', { name: 'Development specs' })).toBeInTheDocument();
  await userEvent.type(screen.getByRole('searchbox', { name: 'Search docs' }), 'never on disk');
  expect(screen.getAllByRole('link').map((l) => l.getAttribute('href'))).toEqual([
    '/p/club-device/d/spec-wa-login',
  ]);

  expect(screen.getByText('Tokens never on disk in clear.')).toBeInTheDocument();
});
