/**
 * Back within one project, like a browser's but scoped: each visited page is kept with the router's
 * position for it (`history.state['sveltekit:metadata'].historyIndex`), so back skips pages of other
 * projects and Home, and a right click lists where the owner was in this project.
 */
export type Visit = { index: number; path: string; label: string; project: string | null };

const KEY = 'sveltekit:metadata';

let visits = $state<Visit[]>([]);
let at = $state(-1);

const position = (): number | null => {
  const state: unknown = typeof history === 'undefined' ? null : history.state;
  const meta =
    typeof state === 'object' && state !== null ? (state as Record<string, unknown>)[KEY] : null;

  const index =
    typeof meta === 'object' && meta !== null
      ? (meta as Record<string, unknown>).historyIndex
      : null;

  return typeof index === 'number' ? index : null;
};

const projectOf = (path: string) => /^\/p\/([^/]+)/.exec(path)?.[1] ?? null;

export const navHistory = {
  /** The pages behind this one in the same project, the latest first. */
  behind(project: string): Visit[] {
    return visits
      .filter((v) => v.index < at && v.project === project)
      .toSorted((a, b) => b.index - a.index);
  },
  /** Call after every navigation, with its type, the page's path and a name for it. */
  track(type: string, path: string, label: string) {
    const index = position();

    if (index === null) return;

    const kept = type === 'popstate' ? visits : visits.filter((v) => v.index < index);

    visits = [
      ...kept.filter((v) => v.index !== index),
      { index, path, label, project: projectOf(path) },
    ];

    at = index;
  },
  go(visit: Visit) {
    history.go(visit.index - at);
  },
  back(project: string) {
    const previous = navHistory.behind(project)[0];

    if (previous) navHistory.go(previous);
  },
};
