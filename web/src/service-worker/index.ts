/// <reference lib="webworker" />

import { version } from '$app/env';
import { assets, immutable, prerendered } from '$app/manifest';
import { buildOfflineResponse } from '../lib/pwa/offline-html.js';
import { shouldBypassCache } from '../lib/pwa/sw-policy.js';

const STATIC_CACHE = `dune-static-${version}`;
const RUNTIME_CACHE = `dune-runtime-${version}`;
const PRECACHE = [...immutable, ...assets, ...prerendered].map((entry) => entry.path);
const PRECACHE_SET = new Set<string>(PRECACHE);
const IS_PROD_BUILD = immutable.length > 0;
const SHELL = '/';

function isServiceWorkerScope(value: unknown): value is ServiceWorkerGlobalScope {
  return (
    typeof value === 'object' &&
    value !== null &&
    'clients' in value &&
    'registration' in value &&
    'skipWaiting' in value
  );
}

async function precacheShell(): Promise<void> {
  if (!IS_PROD_BUILD) return;

  const cache = await caches.open(STATIC_CACHE);
  await cache.addAll(PRECACHE);
  await Promise.allSettled([SHELL, '/manifest.webmanifest'].map((route) => cache.add(route)));
}

async function cleanupOldCaches(): Promise<void> {
  const keys = await caches.keys();
  // The dev server keeps no cache: drop what an older worker stored.
  const stale = IS_PROD_BUILD
    ? keys.filter((key) => key !== STATIC_CACHE && key !== RUNTIME_CACHE)
    : keys;

  await Promise.all(stale.map((key) => caches.delete(key)));
}

async function fetchAndStore(request: Request, cacheName: string): Promise<Response> {
  const response = await fetch(request);

  if (response.ok && response.type === 'basic') {
    const cache = await caches.open(cacheName);
    await cache.put(request, response.clone());
  }

  return response;
}

async function cachedShell(): Promise<Response> {
  const shell = await caches.match(SHELL);

  return shell ?? buildOfflineResponse();
}

/** Network first for pages, so a new build shows at once; the cached shell when offline. */
async function handleNavigation(request: Request): Promise<Response> {
  try {
    return await fetchAndStore(request, RUNTIME_CACHE);
  } catch {
    const cached = await caches.match(request);

    return cached ?? cachedShell();
  }
}

/** Cache first for assets; build assets are immutable and versioned. */
async function handleAsset(request: Request, pathname: string): Promise<Response> {
  const cached = await caches.match(request);

  if (cached) return cached;

  const target = PRECACHE_SET.has(pathname) ? STATIC_CACHE : RUNTIME_CACHE;
  try {
    return await fetchAndStore(request, target);
  } catch {
    return Response.error();
  }
}

const scope: unknown = globalThis;

if (isServiceWorkerScope(scope)) {
  const sw = scope;

  sw.addEventListener('install', (event) => {
    event.waitUntil(precacheShell().then(() => sw.skipWaiting()));
  });

  sw.addEventListener('activate', (event) => {
    event.waitUntil(cleanupOldCaches().then(() => sw.clients.claim()));
  });

  sw.addEventListener('fetch', (event) => {
    const { request } = event;
    const url = new URL(request.url);

    if (shouldBypassCache(url, sw.location.origin, request.method, IS_PROD_BUILD)) return;

    if (request.mode === 'navigate') {
      event.respondWith(handleNavigation(request));

      return;
    }

    event.respondWith(handleAsset(request, url.pathname));
  });
}
