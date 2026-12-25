import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import { workspace } from '../adapters/index.ts';
import DocView from './DocView.svelte';

beforeEach(() => localStorage.clear());

test('renders the plan with its Approve bar; approving updates the bar and the inbox', async () => {
  const { container } = render(DocView, { projectId: 'club-device', docId: 'plan-v2' });

  expect(screen.getByRole('heading', { level: 1, name: 'plan v2: WA login' })).toBeInTheDocument();
  expect(container.querySelector('article.markdown h1')).toHaveTextContent(
    'Plan v2: WA login flow',
  );

  expect(screen.getByText('This plan waits for your approval')).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Approve' }));

  expect(await screen.findByText('Approved')).toBeInTheDocument();
  expect(screen.queryByRole('button', { name: 'Approve' })).toBeNull();
  expect(workspace.inbox().some((i) => i.message_id === 'club-m6')).toBe(false);
});

test('spec has no bar', () => {
  render(DocView, { projectId: 'club-device', docId: 'spec-wa-login' });

  expect(screen.queryByText('This plan waits for your approval')).toBeNull();
  expect(screen.queryByRole('button', { name: 'Approve' })).toBeNull();
});

test('unknown doc', () => {
  render(DocView, { projectId: 'club-device', docId: 'nope' });

  expect(screen.getByRole('heading', { name: 'Doc not found' })).toBeInTheDocument();
  expect(screen.getByRole('link', { name: 'Back to club-device' })).toHaveAttribute(
    'href',
    '/p/club-device',
  );
});
