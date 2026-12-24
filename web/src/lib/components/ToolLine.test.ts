import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import ToolLine from './ToolLine.svelte';

test.each(['running', 'done', 'failed'] as const)('a %s tool call says so', (status) => {
  render(ToolLine, { name: 'run_task', summary: 'build · on build-box', status });
  const line = screen.getByRole('status', { name: `run_task: ${status}` });

  expect(line).toHaveAttribute('data-status', status);
  expect(line).toHaveTextContent('run_task');
  expect(line).toHaveTextContent('build · on build-box');
});
