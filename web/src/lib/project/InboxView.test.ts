import { render, screen } from '@testing-library/svelte';
import { beforeEach, expect, test } from 'vitest';
import { workspace } from '../adapters/index.ts';
import InboxView from './InboxView.svelte';

beforeEach(() => localStorage.clear());

test('lists the three v9 items across projects with links to their threads', () => {
  render(InboxView);
  const links = screen.getAllByRole('link');

  expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Inbox');
  expect(screen.getByText('3 pending · across all projects')).toBeInTheDocument();
  expect(links.map((l) => l.getAttribute('href'))).toEqual([
    '/p/club-device/c/club-wa-login',
    '/p/infra/c/infra-nginx',
    '/p/dune/c/dune-fuzz-adb',
  ]);

  expect(links[0]).toHaveTextContent('#agents › WA login flow · club-device');
});

test('no buttons in the inbox', () => {
  render(InboxView);

  expect(screen.queryAllByRole('button')).toHaveLength(0);
});

test('approving one elsewhere removes it here', async () => {
  render(InboxView);

  workspace.approve('infra-m3');

  await screen.findByText('2 pending · across all projects');
  expect(screen.queryByRole('link', { name: /Deploy to prod/ })).toBeNull();
});

test('empty says nothing needs you', async () => {
  for (const item of workspace.inbox()) workspace.approve(item.message_id);
  render(InboxView);

  expect(screen.getByText('Nothing needs you right now.')).toBeInTheDocument();
});

test('in a project it lists only that project', () => {
  render(InboxView, { projectId: 'dune' });
  const links = screen.getAllByRole('link');

  expect(screen.getByText('1 pending')).toBeInTheDocument();
  expect(links.map((l) => l.getAttribute('href'))).toEqual(['/p/dune/c/dune-fuzz-adb']);
  expect(links[0]).toHaveTextContent('#agents › fuzz adb bridge');
  expect(links[0]).not.toHaveTextContent('· dune');
});
