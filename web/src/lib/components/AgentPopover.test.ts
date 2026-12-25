import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import { clubAgents } from '../adapters/workspace-seed';
import AgentPopover from './AgentPopover.svelte';
import { required, text } from './test-snippets';

const tony = required(
  clubAgents.find((a) => a.name === 'Tony'),
  'Tony',
);

test('shows the profile, what the agent is doing, its latest steps and a way into its session', async () => {
  render(AgentPopover, {
    agent: tony,
    open: true,
    sessionHref: '/p/club-device/a/Tony',
    tail: [
      { kind: 'note', icon: 'zap', text: 'check cancel' },
      { kind: 'tool', name: 'read', summary: 'LinkState.kt', status: 'running' },
    ],
    children: text('Tony avatar'),
  });

  expect(await screen.findByText('reverse engineer')).toBeInTheDocument();
  expect(screen.getByText('explore LoginManager')).toBeInTheDocument();
  expect(screen.getByText('claude · opus')).toBeInTheDocument();
  expect(screen.getByText('devbox')).toBeInTheDocument();
  expect(screen.getByText('12 lessons')).toBeInTheDocument();
  expect(screen.getByText('check cancel')).toBeInTheDocument();
  expect(screen.getByText('LinkState.kt')).toBeInTheDocument();
  expect(screen.getByRole('link', { name: 'Open session' })).toHaveAttribute(
    'href',
    '/p/club-device/a/Tony',
  );
});

test('a click on the picture opens the popover and another closes it', async () => {
  render(AgentPopover, { agent: tony, children: text('Tony avatar') });
  const trigger = screen.getByRole('button', { name: 'Tony, reverse engineer' });

  expect(trigger).toContainElement(screen.getByText('Tony avatar'));
  expect(screen.queryByText('claude · opus')).toBeNull();
  await userEvent.click(trigger);
  expect(await screen.findByText('claude · opus')).toBeInTheDocument();
  await userEvent.click(trigger);
  await vi.waitFor(() => expect(screen.queryByText('claude · opus')).toBeNull());
});
