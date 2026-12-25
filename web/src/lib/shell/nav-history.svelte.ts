/**
 * Back across the whole app, for the arrow beside the project's settings. The router keeps its
 * position in `history.state['sveltekit:metadata'].historyIndex`: back works once that position is
 * past the one the app opened at, and a replaced page keeps its place.
 */
const KEY = 'sveltekit:metadata';

let start: number | null = null;
let at = $state(0);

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

export const navHistory = {
  get canBack() {
    return start !== null && at > start;
  },
  /** Call after every navigation. */
  track() {
    const index = position();

    if (index === null) return;

    start ??= index;
    at = index;
  },
  back: () => history.back(),
};
