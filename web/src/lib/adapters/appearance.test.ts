import { expect, test, vi } from 'vitest';
import { localAppearance } from './appearance.ts';
import { localStore } from './local-store.ts';

test('the pixel font by default; a chosen font is kept and announced', () => {
  const appearance = localAppearance(localStore(null));
  const heard = vi.fn();
  appearance.subscribe(heard);

  expect(appearance.get().font).toBe('pixel');
  appearance.set('font', 'dyslexic');
  expect(appearance.get()).toEqual({ theme: 'gruvbox', font: 'dyslexic' });
  expect(heard).toHaveBeenCalledOnce();
});
