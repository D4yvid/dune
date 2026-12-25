import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import { workspace } from '../../adapters/index.ts';
import { projectMentionables } from '../mentionables.ts';
import MentionPreview from './MentionPreview.svelte';

const P = 'club-device';
const all = projectMentionables(P);
const find = (kind: string, id?: string) =>
  all.find((m) => m.kind === kind && (id === undefined || m.id === id));

test('a symbol shows its code, the cited line marked', () => {
  const symbol = find('symbol', 'LoginManager.start');

  if (!symbol) throw new Error('seed symbol missing');

  const { container } = render(MentionPreview, { projectId: P, mention: symbol });

  expect(container.querySelector('.mark')).toHaveTextContent('fun start');
});

test('a channel shows its last messages; a machine its states; a state its moves', () => {
  const channel = find('channel');
  const machine = find('machine');
  const state = find('state');

  if (!channel || !machine || !state) throw new Error('seed mentionables missing');

  const last = workspace.messages(channel.id).at(-1);
  const { unmount } = render(MentionPreview, { projectId: P, mention: channel });

  expect(screen.getAllByRole('paragraph').length).toBe(
    Math.min(3, workspace.messages(channel.id).length) || 1,
  );

  expect(last).toBeDefined();
  unmount();

  const shown = render(MentionPreview, { projectId: P, mention: machine });
  const states = workspace.stateMachines(P).find((m) => m.id === machine.id)?.states ?? [];

  expect(screen.getAllByRole('listitem')).toHaveLength(states.length);
  shown.unmount();

  render(MentionPreview, { projectId: P, mention: state });
  expect(screen.getByText(/· in /)).toBeInTheDocument();
});
