import { expect, test } from 'vitest';
import { createViewport } from './viewport.svelte';

function fakeQuery(matches: boolean) {
  const listeners = new Set<(event: { matches: boolean }) => void>();

  return {
    query: {
      matches,
      addEventListener: (_: 'change', fn: (event: { matches: boolean }) => void) =>
        listeners.add(fn),
      removeEventListener: (_: 'change', fn: (event: { matches: boolean }) => void) =>
        listeners.delete(fn),
    },
    change(next: boolean) {
      for (const fn of listeners) fn({ matches: next });
    },
  };
}

test('follows the media query and its changes', () => {
  const fake = fakeQuery(true);
  const viewport = createViewport(() => fake.query);

  expect(viewport.narrow).toBe(true);
  fake.change(false);
  expect(viewport.narrow).toBe(false);
});

test('is wide where matchMedia is missing', () => {
  expect(createViewport(() => null).narrow).toBe(false);
});
