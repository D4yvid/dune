/**
 * Back within one project, like a browser's but scoped: each visited page is kept with the router's
 * position for it (`history.state['sveltekit:metadata'].historyIndex`), so back skips pages of other
 * projects and Home, and a right click lists where the owner was in this project.
 */
export type Visit = { index: number; path: string; label: string; project: string | null };

const KEY = 'sveltekit:metadata';

let visits = $state<Visit[]>([]);
let at = $state(-1);

/** A property of an unknown value, when it is an object. */
const field = (value: unknown, key: string): unknown =>
  typeof value === 'object' && value !== null ? Reflect.get(value, key) : undefined;

const position = (): number | null => {
  const state: unknown = typeof history === 'undefined' ? null : history.state;
  const index = field(field(state, KEY), 'historyIndex');

  return typeof index === 'number' ? index : null;
};

const projectOf = (path: string) => /^\/p\/([^/]+)/.exec(path)?.[1] ?? null;

export const navHistory = {
  /**
   * The pages behind this one in the same project, the latest first. A page shows once in a row:
   * coming back to a project from another lands on the page it was on, which is no step back.
   */
  behind(project: string): Visit[] {
    const here = visits.find((v) => v.index === at)?.path;
    const earlier = visits
      .filter((v) => v.index < at && v.project === project)
      .toSorted((a, b) => b.index - a.index);

    return earlier.filter((v, i) => v.path !== (i === 0 ? here : earlier[i - 1]?.path));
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
