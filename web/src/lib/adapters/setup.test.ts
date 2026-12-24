import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { localStore } from './local-store';
import { EMPTY_ONBOARDING, localSetup } from './setup';

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

test('a fresh instance starts onboarding at the first step', () => {
  expect(localSetup(localStore(null)).state()).toEqual(EMPTY_ONBOARDING);
  expect(EMPTY_ONBOARDING).toMatchObject({ step: 0, done: false, installed: [] });
});

test('an install reports rising progress up to 100, then resolves installed', async () => {
  const setup = localSetup(localStore(null));
  const seen: number[] = [];
  const result = setup.install('codex', (pct) => seen.push(pct));

  await vi.runAllTimersAsync();

  expect(await result).toBe('installed');
  expect(seen.at(-1)).toBe(100);
  expect(seen).toEqual([...seen].sort((a, b) => a - b));
  expect(setup.state().installed).toContain('codex');
});

test('two installs progress independently', async () => {
  const setup = localSetup(localStore(null));
  const a: number[] = [];
  const b: number[] = [];
  const first = setup.install('codex', (pct) => a.push(pct));

  await vi.advanceTimersByTimeAsync(500);
  const second = setup.install('kimi', (pct) => b.push(pct));
  await vi.advanceTimersByTimeAsync(300);

  expect(a.at(-1)).toBeGreaterThan(b.at(-1) ?? 100);
  await vi.runAllTimersAsync();
  expect(await Promise.all([first, second])).toEqual(['installed', 'installed']);
  expect(setup.state().installed.sort()).toEqual(['codex', 'kimi']);
});

test('saved choices and the step survive a reload', () => {
  const store = localStore(null);
  localSetup(store).save({ ...EMPTY_ONBOARDING, step: 2, tools: ['gh'], toolPresets: ['web'] });

  expect(localSetup(store).state()).toMatchObject({ step: 2, tools: ['gh'], toolPresets: ['web'] });
});

test('a saved state from an older shape falls back to defaults for missing fields', () => {
  const store = localStore(null);
  store.set('onboarding', { step: 1 });

  expect(localSetup(store).state()).toEqual({ ...EMPTY_ONBOARDING, step: 1 });
});
