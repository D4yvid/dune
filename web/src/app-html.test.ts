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

test('until the app mounts, the page shows the logo, the name and a loading bar', () => {
  const html = read('src/app.html');
  const layout = read('src/routes/+layout.svelte');

  expect(html).toMatch(/<div id="dune-boot"[^>]*role="status"/);
  expect(html).toContain('src="/brand/dune.svg"');
  expect(html).toContain('class="bar"');
  expect(layout).toContain("getElementById('dune-boot')");
});
