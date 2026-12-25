/**
 * A random id. `crypto.randomUUID` exists only in secure contexts (HTTPS, localhost), and the dev
 * server is opened over plain http on the LAN, so it falls back to `getRandomValues`, which works anywhere.
 */
export function newId(): string {
  if (typeof crypto.randomUUID === 'function' && globalThis.isSecureContext)
    return crypto.randomUUID();

  const bytes = crypto.getRandomValues(new Uint8Array(16));

  return Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
}
