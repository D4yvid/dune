import type { LocalStore } from './local-store.ts';

/** What the owner sets on one machine; SSH targets and nodes each read their own fields. */
export type MachineSettings = {
  name?: string;
  /** What it is for, in a line: "builds and emulators". */
  purpose?: string;
  enabled: boolean;
  /** Keep one connection open so none sits idle and is dropped. */
  keepSession: boolean;
  /** SSH: the PTY follows the viewer's size. */
  autoResize: boolean;
  /** SSH: a full PTY; off for log-only remotes. */
  pty: boolean;
  /** Node: the agents that may use it; empty means every agent. */
  agents: string[];
};

/** One use of a machine, for its audit list. */
export type MachineUse = { agent: string; what: string; from: number; to: number | null };

export type MachineSettingsAdapter = {
  get(id: string): MachineSettings;
  set<K extends keyof MachineSettings>(id: string, key: K, value: MachineSettings[K]): void;
  history(id: string): MachineUse[];
  subscribe(listener: () => void): () => void;
};

const KEY = 'dune.machine-settings';
const MIN = 60_000;
const T0 = Date.UTC(2026, 11, 24, 15);

const DEFAULTS: MachineSettings = {
  enabled: true,
  keepSession: false,
  autoResize: true,
  pty: true,
  agents: [],
};

const use = (agent: string, what: string, ago: number, minutes: number | null): MachineUse => ({
  agent,
  what,
  from: T0 - ago * MIN,
  to: minutes === null ? null : T0 - ago * MIN + minutes * MIN,
});

const HISTORY: MachineUse[] = [
  use('Tony', 'run_task test:android (CLUB-28)', 12, null),
  use('Tony', 'run_task build:apk (CLUB-28)', 55, 9),
  use('Ares', 'remote_exec adb logcat', 140, 31),
  use('Pearl', 'run_task docs:build', 300, 2),
  use('Tony', 'run_task test:android (CLUB-21)', 1440, 14),
];

/** Machine settings and use history, in the browser until the daemon has `machine.settings.*`. */
export function localMachineSettings(store: LocalStore): MachineSettingsAdapter {
  const listeners = new Set<() => void>();
  const all = () => store.get<Record<string, Partial<MachineSettings>>>(KEY) ?? {};

  return {
    get: (id) => ({ ...DEFAULTS, ...all()[id] }),
    set(id, key, value) {
      const current = all();
      store.set(KEY, { ...current, [id]: { ...current[id], [key]: value } });

      for (const listener of listeners) listener();
    },
    history: (id) => (id === 'devbox' ? HISTORY.slice(2) : HISTORY),
    subscribe(listener) {
      listeners.add(listener);

      return () => listeners.delete(listener);
    },
  };
}
