import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import { workspace } from '../adapters/index.ts';
import ProjectSidebar from './ProjectSidebar.svelte';

beforeEach(() => localStorage.clear());

const link = (name: string | RegExp) => screen.getByRole('link', { name });

test('lists inbox, notifications, channels with threads and closed count, views, docs, tools', async () => {
  render(ProjectSidebar, { projectId: 'club-device', activePath: '' });

  expect(screen.getByText('club-device')).toBeInTheDocument();
  expect(link(/^Chat/)).toHaveAttribute('href', '/p/club-device/c/club-chat');
  expect(link(/^Inbox/)).toHaveAttribute('href', '/p/club-device/inbox');
  expect(within(link(/^Inbox/)).getByText('1')).toBeInTheDocument();
  expect(link(/^Plan v2 ready/)).toHaveAttribute('href', '/p/club-device/c/club-wa-login');
  expect(screen.queryByRole('link', { name: /Deploy to prod/ })).toBeNull();
  expect(link(/^agents/)).toHaveAttribute('href', '/p/club-device/c/club-agents');
  expect(link(/WA login flow/)).toHaveAttribute('href', '/p/club-device/c/club-wa-login');
  expect(within(link(/WA login flow/)).getByText('plan')).toBeInTheDocument();
  expect(link(/fuzz adb bridge/)).toBeInTheDocument();
  const closed = screen.getByText('14 closed').closest('p');
  // Drawn like a sub item: the pixel branch icon, not a font glyph.
  expect(closed?.querySelector('.tree-branch[data-last="true"]')).not.toBeNull();
  expect(link('device live')).toHaveAttribute('href', '/p/club-device/v/device-live');
  await userEvent.click(screen.getByRole('button', { name: 'Plans' }));
  expect(link(/plan v2: WA login/)).toHaveAttribute('href', '/p/club-device/d/plan-v2');
  expect(within(link(/plan v2: WA login/)).getByText('approve')).toBeInTheDocument();
  expect(link('Symbols')).toHaveAttribute('href', '/p/club-device/t/symbols');
  expect(link('Skills · 7')).toHaveAttribute('href', '/p/club-device/t/skills');
  expect(link('Machines')).toHaveAttribute('href', '/p/club-device/t/machines');
});

test('marks the active entry', () => {
  render(ProjectSidebar, {
    projectId: 'club-device',
    activePath: '/p/club-device/c/club-wa-login',
  });

  expect(link(/WA login flow/)).toHaveAttribute('aria-current', 'page');
  expect(link(/^agents/)).not.toHaveAttribute('aria-current');
});

test("approving drops the inbox badge and the doc's approve badge", async () => {
  render(ProjectSidebar, { projectId: 'club-device', activePath: '/p/club-device/d/plan-v2' });

  workspace.approve('club-m6');

  await waitFor(() => expect(within(link(/^Inbox/)).queryByText('1')).toBeNull());
  expect(within(link(/plan v2: WA login/)).queryByText('approve')).toBeNull();
  expect(within(link(/WA login flow/)).queryByText('plan')).toBeNull();
  expect(screen.queryByRole('link', { name: /Plan v2 ready/ })).toBeNull();
});

test('DOCS opens the docs page; docs sit in folders, closed unless the open doc is inside', async () => {
  render(ProjectSidebar, { projectId: 'club-device', activePath: '/p/club-device/d/plan-v2' });

  expect(link('DOCS')).toHaveAttribute('href', '/p/club-device/d');
  expect(screen.getByRole('button', { name: 'Plans' })).toHaveAttribute('aria-expanded', 'true');
  expect(link(/plan v2: WA login/)).toBeInTheDocument();
  const specs = screen.getByRole('button', { name: 'Development specs' });

  expect(specs).toHaveAttribute('aria-expanded', 'false');
  expect(screen.queryByRole('link', { name: /spec: WA login/ })).toBeNull();
  expect(link('Log book')).toBeInTheDocument();
  await userEvent.click(specs);
  expect(link(/spec: WA login/)).toHaveAttribute('href', '/p/club-device/d/spec-wa-login');
});
