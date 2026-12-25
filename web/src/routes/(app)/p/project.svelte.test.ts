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
  render(Page, { data: { project: 'club-device' } });

  expect(load({ params: { project: 'club-device' } }).pushed).toBe(true);
  expect(screen.getByText('3 pending · across all projects')).toBeInTheDocument();
});

test('a doc is a pushed level showing the doc', async () => {
  const { load } = await import('./[project]/d/[doc]/+page.ts');
  const { default: Page } = await import('./[project]/d/[doc]/+page.svelte');
  const data = load({ params: { project: 'club-device', doc: 'plan-v2' } });
  render(Page, { data });

  expect(data.pushed).toBe(true);
  expect(screen.getByRole('heading', { level: 1, name: 'plan v2: WA login' })).toBeInTheDocument();
});

test('a view is a pushed level showing the view', async () => {
  const { load } = await import('./[project]/v/[view]/+page.ts');
  const { default: Page } = await import('./[project]/v/[view]/+page.svelte');
  const data = load({ params: { project: 'club-device', view: 'test-board' } });
  render(Page, { data });

  expect(data.pushed).toBe(true);
  expect(screen.getByTitle('test board')).toBeInTheDocument();
});

test('a tool is a pushed level showing the tool', async () => {
  const { load } = await import('./[project]/t/[tool]/+page.ts');
  const { default: Page } = await import('./[project]/t/[tool]/+page.svelte');
  const data = load({ params: { project: 'club-device', tool: 'codegraph' } });
  render(Page, { data });

  expect(data.pushed).toBe(true);
  expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('codegraph');
});

test.each(['inbox', 'people'])('/p/<unknown>/%s shows Project not found', async (route) => {
  const pages = {
    inbox: () => import('./[project]/inbox/+page.svelte'),
    people: () => import('./[project]/people/+page.svelte'),
  };

  const { default: Page } = await pages[route as 'inbox' | 'people']();
  render(Page, { data: { project: 'bogus' } });

  expect(screen.getByRole('heading', { name: 'Project not found' })).toBeInTheDocument();
  expect(screen.queryByRole('region', { name: 'Machines' })).toBeNull();
});

test('/p/<unknown>/t/machines shows Project not found, not every machine', async () => {
  const { default: Page } = await import('./[project]/t/[tool]/+page.svelte');
  render(Page, { data: { project: 'bogus', tool: 'machines' } });

  expect(screen.getByRole('heading', { name: 'Project not found' })).toBeInTheDocument();
  expect(screen.queryByText('build-box')).toBeNull();
});

test('widening a phone on /p/<id> opens the first channel', async () => {
  const { viewport } = await import('#lib/shell/viewport.svelte.ts');
  let narrow = $state(true);
  const spy = vi.spyOn(viewport, 'narrow', 'get').mockImplementation(() => narrow);
  await projectPage('club-device');
  expect(goto).not.toHaveBeenCalled();

  narrow = false;

  await vi.waitFor(() =>
    expect(goto).toHaveBeenCalledWith('/p/club-device/c/club-agents', { replaceState: true }),
  );

  spy.mockRestore();
});

test('people on a wide screen goes to the first channel, where the column already shows it', async () => {
  const { default: Page } = await import('./[project]/people/+page.svelte');
  render(Page, { data: { project: 'club-device' } });

  await vi.waitFor(() =>
    expect(goto).toHaveBeenCalledWith('/p/club-device/c/club-agents', { replaceState: true }),
  );
});
