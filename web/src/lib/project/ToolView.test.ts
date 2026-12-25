import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import ToolView from './ToolView.svelte';

const open = (toolId: string) => render(ToolView, { projectId: 'club-device', toolId });

test('symbols group members under their container and the search reads names, kinds and files', async () => {
  open('symbols');
  const search = screen.getByRole('searchbox', { name: 'Search symbols' });

  expect(screen.getByRole('region', { name: 'LoginManager' })).toBeInTheDocument();
  await userEvent.type(search, 'TokenStore');
  // TokenStore with all its members, and LoginManager only for its `store: TokenStore` field.
  expect(screen.getAllByRole('region').map((r) => r.getAttribute('aria-label'))).toEqual([
    'LoginManager',
    'TokenStore',
  ]);

  expect(
    within(screen.getByRole('region', { name: 'LoginManager' })).getAllByRole('listitem'),
  ).toHaveLength(1);

  expect(
    within(screen.getByRole('region', { name: 'TokenStore' })).getAllByRole('listitem'),
  ).toHaveLength(3);

  await userEvent.clear(search);
  await userEvent.type(search, 'adb/');
  expect(screen.getAllByRole('region').map((r) => r.getAttribute('aria-label'))).toEqual([
    'AdbBridge',
    'Adb',
    'club.tools.adb',
  ]);

  await userEvent.clear(search);
  await userEvent.type(search, 'lgmgr');
  expect(screen.getAllByRole('region').map((r) => r.getAttribute('aria-label'))).toEqual([
    'LoginManager',
  ]);
});

test('skills list name, scope and description', () => {
  open('skills');

  expect(screen.getByRole('heading', { level: 1, name: 'Skills · 7' })).toBeInTheDocument();
  expect(screen.getByText('android-keystore')).toBeInTheDocument();
  expect(screen.getAllByText('project')).toHaveLength(3);
  expect(screen.getByText('Write the failing test first')).toBeInTheDocument();
});

test('machines include idle ones', () => {
  open('machines');

  expect(screen.getByText('build-box')).toBeInTheDocument();
  expect(screen.getByText('mac')).toBeInTheDocument();
  expect(screen.getAllByText('idle')).toHaveLength(2);
});

test('unknown tool', () => {
  open('nope');

  expect(screen.getByRole('heading', { name: 'Tool not found' })).toBeInTheDocument();
});
