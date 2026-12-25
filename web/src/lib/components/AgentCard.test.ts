import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import AgentCard from './AgentCard.svelte';

const codex = {
  name: 'Codex',
  description: "OpenAI's coding agent",
  logo: '/brands/agents/codex.svg',
};

test('an idle card offers to install', async () => {
  const oninstall = vi.fn();
  render(AgentCard, { ...codex, status: 'idle', progress: 0, oninstall });

  expect(document.querySelector('img')).toHaveAttribute('src', '/brands/agents/codex.svg');
  await userEvent.click(screen.getByRole('button', { name: 'Install Codex' }));

  expect(oninstall).toHaveBeenCalledOnce();
});

test('an installing card shows its progress instead of the button', () => {
  render(AgentCard, { ...codex, status: 'installing', progress: 40, oninstall: () => {} });

  expect(screen.getByRole('progressbar', { name: 'Installing Codex' })).toHaveAttribute(
    'aria-valuenow',
    '40',
  );

  expect(screen.queryByRole('button')).toBeNull();
});

test('an installed card says so', () => {
  render(AgentCard, { ...codex, status: 'installed', progress: 100, oninstall: () => {} });

  expect(screen.getByText('Installed')).toBeInTheDocument();
  expect(screen.queryByRole('button')).toBeNull();
});

test('a failed card offers to retry', async () => {
  const oninstall = vi.fn();
  render(AgentCard, { ...codex, status: 'failed', progress: 30, oninstall });

  expect(screen.getByText('Install failed')).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Retry installing Codex' }));

  expect(oninstall).toHaveBeenCalledOnce();
});

test('the agent name is a level-2 heading under the page title', () => {
  render(AgentCard, { ...codex, status: 'idle', progress: 0, oninstall: () => {} });

  expect(screen.getByRole('heading', { level: 2, name: 'Codex' })).toBeInTheDocument();
});
