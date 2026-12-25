import { render, screen, within } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import { agents, languages, tools } from '../catalog';
import DoneStep from './DoneStep.svelte';

const noop = () => {};

test('shows one card per group with an icon, a count and what dune sets up', () => {
  render(DoneStep, {
    agents: agents.slice(0, 2),
    tools: tools.slice(0, 3),
    languages: [],
    onback: noop,
    onfinish: noop,
  });

  const agentsCard = screen.getByRole('region', { name: 'Agents' });
  expect(agentsCard.querySelector('svg.icon')).not.toBeNull();
  expect(within(agentsCard).getByText('2')).toBeInTheDocument();
  expect(within(agentsCard).getByText('Run in their own sandbox')).toBeInTheDocument();
  expect(within(agentsCard).getAllByRole('listitem')).toHaveLength(2);

  const toolsCard = screen.getByRole('region', { name: 'Tools' });
  expect(within(toolsCard).getByText('3')).toBeInTheDocument();

  const langCard = screen.getByRole('region', { name: 'Languages' });
  expect(within(langCard).getByText('0')).toBeInTheDocument();
  expect(within(langCard).getByText('None yet')).toBeInTheDocument();
});

test('Back and Open dune sit under the cards', () => {
  render(DoneStep, { agents, tools: [], languages: [], onback: noop, onfinish: noop });

  expect(screen.getByRole('button', { name: 'Back' })).toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Open dune' })).toBeInTheDocument();
});
