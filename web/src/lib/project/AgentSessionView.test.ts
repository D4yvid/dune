import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import AgentSessionView from './AgentSessionView.svelte';

test("shows the agent's session: its task, thinking, tool calls and what it is on now", () => {
  render(AgentSessionView, { projectId: 'club-device', name: 'Tony' });

  expect(screen.getByRole('heading', { name: 'Tony · session' })).toBeInTheDocument();
  expect(screen.getByText('Pearl')).toBeInTheDocument();
  expect(screen.getAllByText('Thinking').length).toBeGreaterThan(0);
  expect(screen.getAllByRole('status').length).toBeGreaterThan(0);
  expect(screen.getByText('explore LoginManager')).toBeInTheDocument();
});

test('the owner steers the agent from the composer', async () => {
  render(AgentSessionView, { projectId: 'club-device', name: 'Tony' });

  await userEvent.click(screen.getByRole('textbox'));
  await userEvent.keyboard('check cancel too{Enter}');
  expect(await screen.findByText('check cancel too')).toBeInTheDocument();
});

test('an unknown agent says so', () => {
  render(AgentSessionView, { projectId: 'club-device', name: 'Nobody' });

  expect(screen.getByText('Agent not found')).toBeInTheDocument();
});
