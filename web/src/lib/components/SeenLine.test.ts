import { render } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import SeenLine from './SeenLine.svelte';

test('lists who saw it, nothing when nobody did', () => {
  const { container, unmount } = render(SeenLine, { names: ['CEO', 'CTO'] });

  expect(container).toHaveTextContent('✓ seen by CEO · CTO');
  unmount();
  expect(render(SeenLine, { names: [] }).container.textContent?.trim()).toBe('');
});
