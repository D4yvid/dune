import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';

const read = (path: string) => readFileSync(path, 'utf8');

test('the service worker stays off while the frontend is being built', () => {
  expect(read('vite.config.ts')).toContain('serviceWorker: { register: false }');
});

test('the page removes a service worker and caches left from before', () => {
  const html = read('src/app.html');

  expect(html).toContain('getRegistrations');
  expect(html).toContain('unregister()');
  expect(html).toContain('caches.delete');
});
