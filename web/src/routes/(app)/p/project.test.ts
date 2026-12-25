import { render, screen } from '@testing-library/svelte';
import { beforeEach, expect, test, vi } from 'vitest';

const goto = vi.fn();
vi.mock('$app/navigation', () => ({ goto }));

beforeEach(() => {
  localStorage.clear();
  goto.mockClear();
});

const projectPage = async (project: string) => {
  const { load } = await import('./[project]/+page.ts');
  const { default: Page } = await import('./[project]/+page.svelte');

  return render(Page, { data: load({ params: { project } }) });
};

test('wide goes to the first channel', async () => {
  await projectPage('club-device');

  expect(goto).toHaveBeenCalledWith('/p/club-device/c/club-agents', { replaceState: true });
});

test('narrow stays on the sidebar level', async () => {
  const { viewport } = await import('#lib/shell/viewport.svelte.ts');
  const spy = vi.spyOn(viewport, 'narrow', 'get').mockReturnValue(true);
  const { load } = await import('./[project]/+page.ts');
  await projectPage('club-device');

  expect(goto).not.toHaveBeenCalled();
  expect(load({ params: { project: 'club-device' } }).pushed).toBe(false);
  spy.mockRestore();
});

test('unknown project offers the way Home, pushed so phones show it', async () => {
  const { load } = await import('./[project]/+page.ts');
  await projectPage('nope');

  expect(goto).not.toHaveBeenCalled();
  expect(screen.getByRole('heading', { name: 'Project not found' })).toBeInTheDocument();
  expect(screen.getByRole('link', { name: 'Back to Home' })).toHaveAttribute('href', '/');
  expect(load({ params: { project: 'nope' } }).pushed).toBe(true);
});

test('people is a pushed level with Team and Machines', async () => {
  const { load } = await import('./[project]/people/+page.ts');
  const { default: Page } = await import('./[project]/people/+page.svelte');
  const data = load({ params: { project: 'club-device' } });
  render(Page, { data });

  expect(data.pushed).toBe(true);
  expect(screen.getByRole('button', { name: /Leads/ })).toBeInTheDocument();
  expect(screen.getByRole('region', { name: 'Machines' })).toBeInTheDocument();
});

test('a channel route is a pushed level showing the thread', async () => {
  const { load } = await import('./[project]/c/[thread]/+page.ts');
  const { default: Page } = await import('./[project]/c/[thread]/+page.svelte');
  const data = load({ params: { project: 'club-device', thread: 'club-wa-login' } });
  render(Page, { data });

  expect(data.pushed).toBe(true);
  expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('agents › WA login flow');
});

test('the inbox is a pushed level across projects', async () => {
  const { load } = await import('./[project]/inbox/+page.ts');
  const { default: Page } = await import('./[project]/inbox/+page.svelte');
  render(Page);

  expect(load({ params: { project: 'club-device' } }).pushed).toBe(true);
  expect(screen.getByText('3 pending · across all projects')).toBeInTheDocument();
});
