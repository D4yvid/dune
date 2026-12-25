import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import ToolView from './ToolView.svelte';

const open = (toolId: string) => render(ToolView, { projectId: 'club-device', toolId });

test('codegraph filters by name and file', async () => {
  open('codegraph');

  expect(screen.getAllByRole('row').length).toBeGreaterThan(10);
  await userEvent.type(screen.getByRole('searchbox', { name: 'Search symbols' }), 'TokenStore');
  expect(screen.getAllByRole('row')).toHaveLength(4);
  await userEvent.clear(screen.getByRole('searchbox', { name: 'Search symbols' }));
  await userEvent.type(screen.getByRole('searchbox', { name: 'Search symbols' }), 'adb/');
  expect(screen.getAllByRole('row')).toHaveLength(2);
  expect(screen.getByText('tools/adb/AdbBridge.kt:5')).toBeInTheDocument();
});

test('skills list name, scope and description', () => {
  open('skills');

  expect(screen.getByRole('heading', { level: 1, name: 'skills · 7' })).toBeInTheDocument();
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
