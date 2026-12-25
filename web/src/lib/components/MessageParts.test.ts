import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import { clubAgents } from '../adapters/workspace-seed';
import MessageParts from './MessageParts.svelte';

test('renders text, mention chips, team mentions and tool lines', () => {
  const { container } = render(MessageParts, {
    agents: clubAgents,
    parts: [
      { kind: 'text', text: 'Hi ' },
      { kind: 'mention', agent: 'Tony' },
      { kind: 'team_mention', team: 'Devs' },
      { kind: 'tool_call', name: 'run_task', summary: 'build · on build-box', status: 'running' },
    ],
  });

  expect(container).toHaveTextContent('Hi');
  expect(screen.getByText('Tony')).toBeInTheDocument();
  expect(screen.getByText('Devs')).toBeInTheDocument();
  expect(container.querySelector('.tool')).toHaveTextContent('build · on build-box');
});

test('approval parts go through the approval snippet, nothing without one', () => {
  const { container } = render(MessageParts, {
    agents: clubAgents,
    parts: [{ kind: 'approval', title: 'plan v2', summary: 's', doc: null }],
  });

  expect(container).not.toHaveTextContent('plan v2');
});
