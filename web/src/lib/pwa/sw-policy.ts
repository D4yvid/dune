const DEV_PATH_PREFIXES = ['/@vite', '/@fs', '/@id', '/__vite', '/node_modules/.vite'] as const;

/** The daemon API and its WebSocket live under `/v1`. */
export function isApiPath(pathname: string): boolean {
  return pathname === '/v1' || pathname.startsWith('/v1/');
}

export function isDevVitePath(pathname: string): boolean {
  return DEV_PATH_PREFIXES.some((prefix) => pathname.startsWith(prefix));
}

/** `prodBuild` false (the dev server): every request goes to the network, so edits show at once. */
export function shouldBypassCache(
  url: URL,
  origin: string,
  method: string,
  prodBuild = true,
): boolean {
  if (!prodBuild) return true;

  if (method !== 'GET') return true;

  if (url.origin !== origin) return true;

  if (isApiPath(url.pathname)) return true;

  if (isDevVitePath(url.pathname)) return true;

  return false;
}
