import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import { clubAgents } from '../adapters/workspace-seed';
import AgentHoverCard from './AgentHoverCard.svelte';
import { required, text } from './test-snippets';

const tony = required(
  clubAgents.find((a) => a.name === 'Tony'),
  'Tony',
);

test('shows role, engine, model, activity, machine and memory when open', async () => {
  render(AgentHoverCard, { agent: tony, open: true, children: text('Tony avatar') });

  expect(await screen.findByText('reverse engineer · claude · opus')).toBeInTheDocument();
  expect(screen.getByText('explore LoginManager')).toBeInTheDocument();
  expect(screen.getByText('devbox')).toBeInTheDocument();
  expect(screen.getByText('12 lessons')).toBeInTheDocument();
});

test('the trigger wraps the child and is focusable for keyboards', () => {
  render(AgentHoverCard, { agent: tony, children: text('Tony avatar') });
  const trigger = screen.getByRole('button', { name: 'Tony, reverse engineer' });

  expect(trigger).toContainElement(screen.getByText('Tony avatar'));
  expect(screen.queryByText('reverse engineer · claude · opus')).toBeNull();
});

test('on a touch screen a tap opens the card and another closes it', async () => {
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: query === '(pointer: coarse)' }));

  render(AgentHoverCard, { agent: tony, children: text('Tony avatar') });
  const trigger = screen.getByRole('button', { name: 'Tony, reverse engineer' });

  await userEvent.click(trigger);
  expect(await screen.findByText('reverse engineer · claude · opus')).toBeInTheDocument();
  await userEvent.click(trigger);
  await vi.waitFor(() => expect(screen.queryByText('reverse engineer · claude · opus')).toBeNull());
  vi.unstubAllGlobals();
});
