import { describe, expect, test } from 'vitest';
import { computeViewportKeyboardHeight, detectInstallCapabilities } from './capabilities';
import { shouldBypassCache } from './sw-policy';

describe('pwa/install', () => {
  test('detects browser vs standalone capabilities for iOS, Android, and Navigator.install()', () => {
    expect(
      detectInstallCapabilities({
        displayMode: 'browser',
        platform: 'ios',
        hasDeferredPrompt: false,
        hasPushApis: true,
      }),
    ).toEqual({
      isStandalone: false,
      canPromptInstall: false,
      needsManualIosInstall: true,
      supportsWebPush: false,
      shouldShowPrompt: true,
    });

    expect(
      detectInstallCapabilities({
        displayMode: 'standalone',
        platform: 'ios',
        hasDeferredPrompt: false,
        hasPushApis: true,
      }),
    ).toEqual({
      isStandalone: true,
      canPromptInstall: false,
      needsManualIosInstall: false,
      supportsWebPush: true,
      shouldShowPrompt: false,
    });

    expect(
      detectInstallCapabilities({
        displayMode: 'browser',
        platform: 'android',
        hasDeferredPrompt: true,
        hasPushApis: true,
      }),
    ).toEqual({
      isStandalone: false,
      canPromptInstall: true,
      needsManualIosInstall: false,
      supportsWebPush: true,
      shouldShowPrompt: true,
    });

    expect(
      detectInstallCapabilities({
        displayMode: 'browser',
        platform: 'desktop',
        hasDeferredPrompt: false,
        hasNavigatorInstall: true,
        hasPushApis: true,
      }),
    ).toEqual({
      isStandalone: false,
      canPromptInstall: true,
      needsManualIosInstall: false,
      supportsWebPush: true,
      shouldShowPrompt: true,
    });
  });
});

describe('pwa/keyboard', () => {
  test('ignores small URL bar jitter and reports real virtual keyboard height', () => {
    expect(computeViewportKeyboardHeight(844, 790, 0)).toBe(0);
    expect(computeViewportKeyboardHeight(844, 510, 0)).toBe(334);
  });
});

describe('pwa/service-worker policy', () => {
  test('bypasses API, cross-origin, non-GET, and Vite dev endpoints while caching app assets', () => {
    const origin = 'https://dune.local:5173';
    expect(shouldBypassCache(new URL(`${origin}/v1/auth/login`), origin, 'GET')).toBe(true);
    expect(shouldBypassCache(new URL(`${origin}/@vite/client`), origin, 'GET')).toBe(true);
    expect(shouldBypassCache(new URL('https://example.com/a.js'), origin, 'GET')).toBe(true);
    expect(shouldBypassCache(new URL(`${origin}/settings`), origin, 'POST')).toBe(true);

    expect(shouldBypassCache(new URL(`${origin}/settings`), origin, 'GET')).toBe(false);
    expect(shouldBypassCache(new URL(`${origin}/_app/immutable/entry.js`), origin, 'GET')).toBe(
      false,
    );

    expect(
      shouldBypassCache(new URL(`${origin}/fonts/scientifica-regular.woff2`), origin, 'GET'),
    ).toBe(false);
  });
});

describe('pwa/service-worker policy for the dune daemon', () => {
  const origin = 'https://dune.local';

  test('never touches the daemon API or the WebSocket', () => {
    expect(shouldBypassCache(new URL(`${origin}/v1/ws`), origin, 'GET')).toBe(true);
    expect(shouldBypassCache(new URL(`${origin}/v1`), origin, 'GET')).toBe(true);
  });

  test('caches app routes that only look like the API', () => {
    expect(shouldBypassCache(new URL(`${origin}/v1x`), origin, 'GET')).toBe(false);
    expect(shouldBypassCache(new URL(`${origin}/__design_kit`), origin, 'GET')).toBe(false);
  });
});

describe('pwa/service-worker in the dev server', () => {
  const origin = 'https://dune.local';

  test('bypasses every request, so edited source files are never served stale', () => {
    expect(
      shouldBypassCache(new URL(`${origin}/src/lib/components/Icon.svelte`), origin, 'GET', false),
    ).toBe(true);

    expect(shouldBypassCache(new URL(`${origin}/settings`), origin, 'GET', false)).toBe(true);
  });
});
