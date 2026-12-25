import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import ViewPane from './ViewPane.svelte';

test('sandboxed iframe with srcdoc, no same-origin', () => {
  render(ViewPane, { projectId: 'club-device', viewId: 'device-live' });
  const frame = screen.getByTitle('device live');

  expect(frame.tagName).toBe('IFRAME');
  expect(frame).toHaveAttribute('sandbox', 'allow-scripts');
  expect(frame.getAttribute('srcdoc')).toContain('device stream');
  expect(frame).not.toHaveAttribute('src');
});

test('unknown view', () => {
  render(ViewPane, { projectId: 'club-device', viewId: 'nope' });

  expect(screen.getByRole('heading', { name: 'View not found' })).toBeInTheDocument();
});
