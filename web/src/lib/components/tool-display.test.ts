import { expect, test } from 'vitest';
import { toolDisplay } from './tool-display';

test.each([
  ['run_task', 'Run Task', 'terminal'],
  ['codegraph.rename', 'Rename', 'circuit-board'],
  ['read_file', 'Read File', 'file-text'],
  ['edit_file', 'Edit File', 'pencil'],
  ['web.fetch', 'Fetch', 'globe'],
  ['git.commit', 'Commit', 'git-branch'],
  ['search', 'Search', 'search'],
  ['frobnicate_widgets', 'Frobnicate Widgets', 'tools'],
])('%s shows as %s with the %s icon', (name, label, icon) => {
  expect(toolDisplay(name)).toEqual({ label, icon });
});

test('drops MCP-style namespaces, keeping only the action', () => {
  expect(toolDisplay('mcp__codegraph__find_references').label).toBe('Find References');
});

test('a bare namespace with a trailing separator still has a name', () => {
  expect(toolDisplay('codegraph.').label).toBe('Codegraph');
});
