import type { ErrorCode } from '../proto/ErrorCode.ts';
import type { LocalStore } from './local-store.ts';

/** Why a login failed: a daemon error code, or `offline` when it cannot be reached. */
export type LoginFailure = ErrorCode | 'offline';

export type LoginResult = { ok: true } | { ok: false; code: LoginFailure };

export interface AuthAdapter {
  /** Trades the owner password for this device's session. */
  login(password: string): Promise<LoginResult>;
  /** Whether this device has signed in (the daemon's cookie is HttpOnly, so a marker is kept). */
  signedIn(): boolean;
  signOut(): Promise<void>;
}

/** Where the signed-in marker lives in the local store. */
const SESSION_KEY = 'session';

type Session = { device: string; since: number };

/** Every daemon error code; a `Record` so a code added to the protocol must be listed. */
const ERROR_CODES: Record<ErrorCode, true> = {
  bad_request: true,
  unknown_command: true,
  unauthorized: true,
  forbidden: true,
  not_available: true,
  unsupported_protocol: true,
  rate_limited: true,
  busy: true,
  internal: true,
  conflict: true,
};

function isErrorCode(value: unknown): value is ErrorCode {
  return typeof value === 'string' && Object.hasOwn(ERROR_CODES, value);
}

async function failureCode(response: Response): Promise<ErrorCode> {
  const body: unknown = await response.json().catch(() => null);
  const code = typeof body === 'object' && body !== null && 'code' in body ? body.code : null;

  return isErrorCode(code) ? code : 'internal';
}

/** The daemon's `POST /v1/auth/login`. */
export function liveAuth(fetchFn: typeof fetch, device: string, store: LocalStore): AuthAdapter {
  return {
    signedIn: () => store.get<Session>(SESSION_KEY) !== null,
    async signOut() {
      store.remove(SESSION_KEY);
    },
    async login(password) {
      let response: Response;

      try {
        response = await fetchFn('/v1/auth/login', {
          method: 'POST',
          credentials: 'same-origin',
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify({ password, device_name: device }),
        });
      } catch {
        return { ok: false, code: 'offline' };
      }

      if (!response.ok) return { ok: false, code: await failureCode(response) };

      store.set(SESSION_KEY, { device, since: Date.now() } satisfies Session);

      return { ok: true };
    },
  };
}

/** The password the local (demo) adapter accepts. */
export const DEMO_PASSWORD = 'dune-demo';

/** Runs without a daemon: the demo password signs in, the session lives in the local store. */
export function localAuth(store: LocalStore, device: string): AuthAdapter {
  return {
    async login(password) {
      if (password !== DEMO_PASSWORD) return { ok: false, code: 'unauthorized' };

      store.set(SESSION_KEY, { device, since: Date.now() } satisfies Session);

      return { ok: true };
    },
    signedIn: () => store.get<Session>(SESSION_KEY) !== null,
    async signOut() {
      store.remove(SESSION_KEY);
    },
  };
}

const BROWSERS: [RegExp, string][] = [
  [/Edg\//, 'Edge'],
  [/Firefox\//, 'Firefox'],
  [/Chrome\//, 'Chrome'],
  [/Safari\//, 'Safari'],
];

const PLATFORMS: [RegExp, string][] = [
  [/iPhone/, 'iPhone'],
  [/iPad/, 'iPad'],
  [/Android/, 'Android'],
  [/Mac OS X/, 'macOS'],
  [/Windows/, 'Windows'],
  [/Linux/, 'Linux'],
];

function first(table: [RegExp, string][], ua: string): string | undefined {
  return table.find(([pattern]) => pattern.test(ua))?.[1];
}

/** A readable device name for the devices list, such as "Firefox on Linux". */
export function deviceName(ua: string): string {
  const browser = first(BROWSERS, ua);
  const platform = first(PLATFORMS, ua);

  if (browser && platform) return `${browser} on ${platform}`;

  return browser ?? platform ?? 'Browser';
}
