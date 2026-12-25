import { render } from '@testing-library/svelte';
import { beforeAll, expect, test } from 'vitest';

beforeAll(() => {
  Object.defineProperty(window, 'devicePixelRatio', { value: 2, configurable: true });
});

test('at 2x the normal icon stays 18px', async () => {
  const { default: Icon } = await import('./Icon.svelte');
  const { container } = render(Icon, { name: 'home' });

  expect(container.querySelector('svg')).toHaveAttribute('width', '18');
});
