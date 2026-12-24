import type { ErrorCode } from '../proto/ErrorCode.ts';

/** Why a login failed: a daemon error code, or `offline` when it cannot be reached. */
export type LoginFailure = ErrorCode | 'offline';

export type LoginResult = { ok: true } | { ok: false; code: LoginFailure };

export interface AuthAdapter {
  /** Trades the owner password for this device's token cookie. */
  login(password: string): Promise<LoginResult>;
}

const ERROR_CODES: readonly string[] = [
  'bad_request',
  'unknown_command',
  'unauthorized',
  'not_available',
  'unsupported_protocol',
  'rate_limited',
  'internal',
] satisfies ErrorCode[];

function isErrorCode(value: unknown): value is ErrorCode {
  return typeof value === 'string' && ERROR_CODES.includes(value);
}

async function failureCode(response: Response): Promise<ErrorCode> {
  const body: unknown = await response.json().catch(() => null);
  const code = typeof body === 'object' && body !== null && 'code' in body ? body.code : null;

  return isErrorCode(code) ? code : 'internal';
}

/** The daemon's `POST /v1/auth/login`. */
export function liveAuth(fetchFn: typeof fetch, device: string): AuthAdapter {
  return {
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

      if (response.ok) return { ok: true };

      return { ok: false, code: await failureCode(response) };
    },
  };
}

/** The password the fixtures accept. */
export const FIXTURE_PASSWORD = 'dune';

export const fixturesAuth: AuthAdapter = {
  async login(password) {
    return password === FIXTURE_PASSWORD ? { ok: true } : { ok: false, code: 'unauthorized' };
  },
};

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
