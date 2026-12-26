import type { LocalStore } from './local-store.ts';

/** The app's face: the pixel font, one for dyslexia, or a plain sans serif with a mono for code. */
export type FontChoice = 'pixel' | 'dyslexic' | 'sans';

export type Appearance = { theme: 'gruvbox'; font: FontChoice };

export type AppearanceAdapter = {
  get(): Appearance;
  set<K extends keyof Appearance>(key: K, value: Appearance[K]): void;
  subscribe(listener: () => void): () => void;
};

const KEY = 'dune.appearance';
const DEFAULTS: Appearance = { theme: 'gruvbox', font: 'pixel' };

/** Appearance kept on this device: it is about the screen, not the account. */
export function localAppearance(store: LocalStore): AppearanceAdapter {
  const listeners = new Set<() => void>();

  return {
    get: () => ({ ...DEFAULTS, ...store.get<Partial<Appearance>>(KEY) }),
    set(key, value) {
      store.set(KEY, { ...DEFAULTS, ...store.get<Partial<Appearance>>(KEY), [key]: value });

      for (const listener of listeners) listener();
    },
    subscribe(listener) {
      listeners.add(listener);

      return () => listeners.delete(listener);
    },
  };
}
