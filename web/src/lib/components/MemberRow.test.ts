import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import { clubAgents } from '../adapters/workspace-seed';
import MemberRow from './MemberRow.svelte';
import { required } from './test-snippets';

const agent = (name: string) =>
  required(
    clubAgents.find((a) => a.name === name),
    name,
  );

test('shows status, name, activity and machine', () => {
  render(MemberRow, { agent: agent('Mark') });

  expect(screen.getByText('Mark')).toBeInTheDocument();
  expect(screen.getByText('build')).toBeInTheDocument();
  expect(screen.getByText('build-box')).toBeInTheDocument();
  expect(screen.getByRole('img', { name: /working/i })).toBeInTheDocument();
});

test('an idle agent without a machine says idle', () => {
  render(MemberRow, { agent: agent('Owen') });

  expect(screen.getByText('idle')).toBeInTheDocument();
});

test("the name takes its team's hue", () => {
  render(MemberRow, { agent: agent('Tony'), tone: 'blue' });

  expect(screen.getByText('Tony')).toHaveAttribute('data-hue', 'blue');
});
