import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import ToolLine from './ToolLine.svelte';

test.each(['running', 'done', 'failed'] as const)('a %s tool call says so', (status) => {
  render(ToolLine, { name: 'run_task', summary: 'build · on build-box', status });
  const line = screen.getByRole('status', { name: `Run Task: ${status}` });

  expect(line).toHaveAttribute('data-status', status);
});

test('reads as an icon, a readable name and its parameters in parentheses', () => {
  const { container } = render(ToolLine, {
    name: 'run_task',
    summary: 'build · on build-box',
    status: 'running',
  });

  const line = screen.getByRole('status');

  expect(line).toHaveTextContent('Run Task(build · on build-box)');
  expect(container.querySelector('svg.icon')).not.toBeNull();
});

test('an empty summary still shows the parentheses', () => {
  render(ToolLine, { name: 'git.status', summary: '', status: 'done' });

  expect(screen.getByRole('status')).toHaveTextContent('Git Status()');
});
