import type { LocalStore } from './local-store.ts';

/** A project as the rail shows it. Grows with the project screen. */
export type Project = { id: string; name: string; pending: number; working: boolean };

export type ProjectsAdapter = { list(): Project[] };

const KEY = 'projects';

/** v9's sample projects, so the shell has something to show before the daemon. */
const SAMPLES: Project[] = [
  { id: 'club-device', name: 'club-device', pending: 1, working: false },
  { id: 'dune', name: 'dune', pending: 0, working: true },
  { id: 'infra', name: 'infra', pending: 1, working: false },
];

export function localProjects(store: LocalStore): ProjectsAdapter {
  return {
    list() {
      const saved = store.get<Project[]>(KEY);

      if (saved) return saved;

      store.set(KEY, SAMPLES);

      return SAMPLES;
    },
  };
}
