import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import { clubAgents } from '../adapters/workspace-seed';
import { seedMachines } from '../adapters/workspace-seed-more';
import MachineRow from './MachineRow.svelte';
import { required } from './test-snippets';

test('shows the name, the three stats and the users', () => {
  const machine = required(seedMachines[0], 'machine');
  const users = clubAgents.filter((a) => machine.used_by.includes(a.name));
  const { container } = render(MachineRow, { machine, users });

  expect(screen.getByText('build-box')).toBeInTheDocument();
  expect(container).toHaveTextContent('72%');
  expect(container).toHaveTextContent('32%');
  expect(container).toHaveTextContent('28%');
  expect(container.querySelectorAll('.users canvas, .users img')).toHaveLength(2);
});
