/**
 * The app's local key-value store: JSON values under `dune:` in
 * localStorage, or in memory when storage is unavailable (private mode,
 * blocked). Larger data (threads, messages) will move to IndexedDB.
 */
export interface LocalStore {
  get<T>(key: string): T | null;
  set(key: string, value: unknown): void;
  remove(key: string): void;
}

const PREFIX = 'dune:';

function memoryStore(): LocalStore {
  const values = new Map<string, string>();

  return storageStore({
    getItem: (key) => values.get(key) ?? null,
    setItem: (key, value) => void values.set(key, value),
    removeItem: (key) => void values.delete(key),
  });
}

type Backing = Pick<Storage, 'getItem' | 'setItem' | 'removeItem'>;

function storageStore(storage: Backing): LocalStore {
  return {
    get<T>(key: string): T | null {
      const raw = storage.getItem(PREFIX + key);

      if (raw === null) return null;

      try {
        return JSON.parse(raw);
      } catch {
        return null;
      }
    },
    set(key, value) {
      storage.setItem(PREFIX + key, JSON.stringify(value));
    },
    remove(key) {
      storage.removeItem(PREFIX + key);
    },
  };
}

export function localStore(storage: Backing | null): LocalStore {
  return storage ? storageStore(storage) : memoryStore();
}

/** The browser's localStorage, or null where reading it throws. */
export function browserStorage(): Storage | null {
  try {
    return typeof localStorage === 'undefined' ? null : localStorage;
  } catch {
    return null;
  }
}
