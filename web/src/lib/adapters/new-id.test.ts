import { expect, test, vi } from 'vitest';
import { newId } from './new-id.ts';

test('works without randomUUID (plain http on the LAN) and gives distinct ids', () => {
  vi.stubGlobal('isSecureContext', false);

  const a = newId();
  const b = newId();

  expect(a).toMatch(/^[0-9a-f]{32}$/);
  expect(a).not.toBe(b);
  vi.unstubAllGlobals();
});
