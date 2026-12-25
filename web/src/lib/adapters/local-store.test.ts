import { beforeEach, expect, test } from 'vitest';
import { localStore } from './local-store';

beforeEach(() => localStorage.clear());

test('keeps JSON values under the dune: namespace', () => {
  const store = localStore(localStorage);

  store.set('session', { device: 'Firefox on Linux' });

  expect(localStorage.getItem('dune:session')).toBe('{"device":"Firefox on Linux"}');
  expect(store.get('session')).toEqual({ device: 'Firefox on Linux' });
});

test('a missing or unreadable value reads as null', () => {
  const store = localStore(localStorage);
  localStorage.setItem('dune:broken', '{nope');

  expect(store.get('absent')).toBeNull();
  expect(store.get('broken')).toBeNull();
});

test('removes values', () => {
  const store = localStore(localStorage);
  store.set('session', 1);

  store.remove('session');

  expect(store.get('session')).toBeNull();
});

test('without storage (private mode, blocked) it keeps values in memory', () => {
  const store = localStore(null);

  store.set('session', true);

  expect(store.get('session')).toBe(true);
});
