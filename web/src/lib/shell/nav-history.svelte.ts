/**
 * Back and forward across the whole app, for the arrows beside the project's settings. The router
 * keeps its own position in `history.state`; a new page drops the pages ahead, a back or forward
 * moves within them, and a replaced page keeps its place.
 */
const KEY = 'sveltekit:history';

let start: number | null = null;
let at = $state(0);
let last = $state(0);

const position = (): number | null => {
  const state: unknown = typeof history === 'undefined' ? null : history.state;
  const index =
    typeof state === 'object' && state !== null ? (state as Record<string, unknown>)[KEY] : null;

  return typeof index === 'number' ? index : null;
};

export const navHistory = {
  get canBack() {
    return start !== null && at > start;
  },
  get canForward() {
    return at < last;
  },
  /** Call after every navigation, with its type (`link`, `goto`, `popstate`, `enter`…). */
  track(type: string) {
    const index = position();

    if (index === null) return;

    start ??= index;
    at = index;

    if (type !== 'popstate' || index > last) last = index;
  },
  back: () => history.back(),
  forward: () => history.forward(),
};
