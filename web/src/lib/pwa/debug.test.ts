import { expect, test } from 'vitest';
import { setViewportDebug, viewportDebug } from './debug.svelte.ts';

test('the viewport overlay switch is kept on this device', () => {
  setViewportDebug(true);
  expect(viewportDebug.on).toBe(true);
  expect(localStorage.getItem('dune.debug')).toBe('viewport');

  setViewportDebug(false);
  expect(viewportDebug.on).toBe(false);
  expect(localStorage.getItem('dune.debug')).toBeNull();
});
