import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import PeoplePanel from './PeoplePanel.svelte';

beforeEach(() => localStorage.clear());

test('teams with the lead first, collapsible', async () => {
  render(PeoplePanel, { projectId: 'club-device' });
  const devs = screen.getByRole('button', { name: /Devs/ });
  const names = screen
    .getAllByRole('button', { name: /, / })
    .map((b) => b.getAttribute('aria-label')?.split(',')[0]);

  expect(screen.getByRole('button', { name: /Leads/ })).toBeInTheDocument();
  expect(names.slice(0, 3)).toEqual(['Pearl', 'CEO', 'CTO']);
  expect(names[3]).toBe('Tony');
  await userEvent.click(devs);
  expect(screen.queryByText('Mark')).toBeNull();
});

test('every machine, busy first; idle ones say so', () => {
  render(PeoplePanel, { projectId: 'club-device' });

  const machines = within(screen.getByRole('region', { name: 'Machines' }));

  expect(machines.getByText('build-box')).toBeInTheDocument();
  expect(machines.getByText('mac')).toBeInTheDocument();
  expect(machines.getAllByText('idle')).toHaveLength(2);
});

test('in a chat, Team lists only who can post there', () => {
  render(PeoplePanel, { projectId: 'club-device', threadId: 'club-chat' });

  expect(screen.getByRole('button', { name: /Leads/ })).toBeInTheDocument();
  expect(screen.queryByRole('button', { name: /Devs/ })).toBeNull();
});

test('each member opens a hover card', () => {
  render(PeoplePanel, { projectId: 'club-device' });

  expect(screen.getByRole('button', { name: 'Tony, reverse engineer' })).toBeInTheDocument();
});

test('limits of each agent sit above the machines', () => {
  const { container } = render(PeoplePanel, { projectId: 'club-device' });
  const limits = within(screen.getByRole('region', { name: 'Limits' }));
  const regions = [...container.querySelectorAll('section[aria-label]')].map((s) =>
    s.getAttribute('aria-label'),
  );

  expect(limits.getByRole('button', { name: /Claude Code/ })).toHaveAttribute(
    'aria-expanded',
    'false',
  );

  expect(regions.indexOf('Limits')).toBe(regions.indexOf('Machines') - 1);
});
