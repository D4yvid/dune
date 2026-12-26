import { afterEach, expect, test, vi } from 'vitest';
import { jobOf, runJob } from './installs.svelte.ts';

afterEach(() => vi.useRealTimers());

test('an install moves from 0 to done, flashes for a second, then is no longer under way', () => {
  vi.useFakeTimers();
  runJob('rust', false, () => 0.5);

  expect(jobOf('rust')).toEqual({ value: 0, removing: false });
  vi.advanceTimersByTime(120);
  expect(jobOf('rust')?.value).toBeGreaterThan(0);
  // 0.09 a tick: done after 12 ticks.
  vi.advanceTimersByTime(1440);
  expect(jobOf('rust')).toEqual({ value: 1, removing: false, done: true });
  vi.advanceTimersByTime(1000);
  expect(jobOf('rust')).toBeNull();
});

test('unchecking during an install turns it into a removal', () => {
  vi.useFakeTimers();
  runJob('go', false, () => 0);
  vi.advanceTimersByTime(240);
  runJob('go', true, () => 0);

  expect(jobOf('go')).toEqual({ value: 0, removing: true });
  vi.advanceTimersByTime(6000);
  expect(jobOf('go')).toBeNull();
});
