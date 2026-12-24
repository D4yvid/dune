import { expect, test } from 'vitest';
import { toolDisplay } from './tool-display';

test.each([
  ['run_task', 'Run Task', 'terminal'],
  ['codegraph.rename', 'Codegraph Rename', 'circuit-board'],
  ['read_file', 'Read File', 'file-text'],
  ['edit_file', 'Edit File', 'pencil'],
  ['web.fetch', 'Web Fetch', 'globe'],
  ['git.commit', 'Git Commit', 'git-branch'],
  ['search', 'Search', 'search'],
  ['frobnicate_widgets', 'Frobnicate Widgets', 'tools'],
])('%s shows as %s with the %s icon', (name, label, icon) => {
  expect(toolDisplay(name)).toEqual({ label, icon });
});

test('collapses repeated separators and keeps acronyms readable', () => {
  expect(toolDisplay('mcp__run__task').label).toBe('Mcp Run Task');
});
