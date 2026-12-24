import { type AuthAdapter, deviceName, fixturesAuth, liveAuth } from './auth.ts';

/**
 * `fixtures` runs the UI without a daemon (the default for `bun run dev`);
 * `live` talks to it. Override with VITE_DUNE_ADAPTER=live|fixtures.
 */
const mode = import.meta.env.VITE_DUNE_ADAPTER ?? (import.meta.env.DEV ? 'fixtures' : 'live');

export const auth: AuthAdapter =
  mode === 'fixtures'
    ? fixturesAuth
    : liveAuth((input, init) => fetch(input, init), deviceName(navigator.userAgent));
