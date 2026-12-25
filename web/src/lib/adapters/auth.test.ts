import { expect, test, vi } from 'vitest';
import { DEMO_PASSWORD, deviceName, liveAuth, localAuth } from './auth';
import { localStore } from './local-store';

function reply(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { 'content-type': 'application/json' },
  });
}

test('live login posts the password and a device name, with cookies', async () => {
  const fetchFn = vi.fn(async () => reply(200, { device_id: 'd1' }));
  const result = await liveAuth(fetchFn, 'Firefox on Linux', localStore(null)).login('hunter2');

  expect(result).toEqual({ ok: true });
  expect(fetchFn).toHaveBeenCalledWith('/v1/auth/login', {
    method: 'POST',
    credentials: 'same-origin',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ password: 'hunter2', device_name: 'Firefox on Linux' }),
  });
});

test.each([
  [401, 'unauthorized'],
  [429, 'rate_limited'],
  [400, 'bad_request'],
  [403, 'forbidden'],
  [503, 'busy'],
])('live login maps HTTP %d to %s', async (status, code) => {
  const fetchFn = vi.fn(async () => reply(status, { code }));

  expect(await liveAuth(fetchFn, 'x', localStore(null)).login('pw')).toEqual({ ok: false, code });
});

test('a live login keeps a signed-in marker until sign out', async () => {
  const fetchFn = vi.fn(async () => reply(200, { device_id: 'd1' }));
  const auth = liveAuth(fetchFn, 'x', localStore(null));

  expect(auth.signedIn()).toBe(false);
  await auth.login('pw');
  expect(auth.signedIn()).toBe(true);
  await auth.signOut();
  expect(auth.signedIn()).toBe(false);
});

test('live login reports an unreachable daemon as offline', async () => {
  const fetchFn = vi.fn(async () => {
    throw new TypeError('Failed to fetch');
  });

  expect(await liveAuth(fetchFn, 'x', localStore(null)).login('pw')).toEqual({
    ok: false,
    code: 'offline',
  });
});

test('a reply without a known code is internal', async () => {
  const fetchFn = vi.fn(async () => new Response('<html>', { status: 502 }));

  expect(await liveAuth(fetchFn, 'x', localStore(null)).login('pw')).toEqual({
    ok: false,
    code: 'internal',
  });
});

test('the local adapter accepts only the demo password', async () => {
  const auth = localAuth(localStore(null), 'Firefox on Linux');

  expect(DEMO_PASSWORD).toBe('dune-demo');
  expect(await auth.login('nope')).toEqual({ ok: false, code: 'unauthorized' });
  expect(auth.signedIn()).toBe(false);
  expect(await auth.login('dune-demo')).toEqual({ ok: true });
  expect(auth.signedIn()).toBe(true);
});

test('a local session survives a reload and ends on sign out', async () => {
  const store = localStore(null);
  await localAuth(store, 'x').login('dune-demo');
  const reloaded = localAuth(store, 'x');

  expect(reloaded.signedIn()).toBe(true);
  await reloaded.signOut();
  expect(localAuth(store, 'x').signedIn()).toBe(false);
});

test.each([
  ['Mozilla/5.0 (X11; Linux aarch64; rv:140.0) Gecko/20100101 Firefox/140.0', 'Firefox on Linux'],
  [
    'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Version/18.0 Mobile/15E148 Safari/604.1',
    'Safari on iPhone',
  ],
  [
    'Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 Chrome/140.0 Mobile Safari/537.36',
    'Chrome on Android',
  ],
  [
    'Mozilla/5.0 (Macintosh; Intel Mac OS X 15_0) AppleWebKit/537.36 Chrome/140.0 Safari/537.36 Edg/140.0',
    'Edge on macOS',
  ],
  ['', 'Browser'],
])('names the device from its user agent', (ua, name) => {
  expect(deviceName(ua)).toBe(name);
});
