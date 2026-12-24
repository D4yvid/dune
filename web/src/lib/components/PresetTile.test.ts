import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import PresetTile from './PresetTile.svelte';

const k8s = {
  name: 'Kubernetes',
  description: 'Clusters, charts and containers',
  icon: 'ship',
} as const;

test.each([
  ['on', 'true'],
  ['off', 'false'],
  ['mixed', 'mixed'],
] as const)('a preset that is %s is pressed=%s', (state, pressed) => {
  render(PresetTile, { ...k8s, state, onclick: () => {} });

  expect(screen.getByRole('button', { name: /Kubernetes/ })).toHaveAttribute(
    'aria-pressed',
    pressed,
  );
});

test('shows its icon on the left, then its title over its description', async () => {
  const onclick = vi.fn();
  render(PresetTile, { ...k8s, state: 'off', onclick });
  const button = screen.getByRole('button', { name: /Kubernetes/ });
  const [first, second] = button.children;

  expect(first?.querySelector('svg.icon')).not.toBeNull();
  expect(second).toHaveTextContent('Kubernetes');
  expect(second).toHaveTextContent('Clusters, charts and containers');
  await userEvent.click(screen.getByRole('button'));

  expect(onclick).toHaveBeenCalledOnce();
});
