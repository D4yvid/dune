/**
 * The phone's stack of pushed pages. Each forward step from a pushed page pushes a level, so it
 * slides in and the back gesture pulls it away over the page before it; going back pops levels.
 * Only the top level is live: a level below holds a still copy of how its page looked, which the
 * back gesture uncovers, and turns live again once the router brings that page back.
 */
export type Level = { id: string; still: Node | null };

let counter = 0;

/** The first level keeps one id, the wide screen's too, so a rotation keeps its page mounted. */
const FIRST = 'center';

export function routeStack() {
  let levels = $state<Level[]>([]);
  let pending: Node | null = null;

  return {
    get levels() {
      return levels;
    },
    /** Before leaving a page: keep a still copy of it, for the level it is about to become. */
    keep(page: Element | null) {
      pending = page ? page.cloneNode(true) : null;
    },
    /** After a navigation: the new page is pushed or not, and how it was reached. */
    arrive(pushed: boolean, type: string, delta = -1) {
      if (!pushed) {
        levels = [];

        return;
      }

      if (levels.length === 0 || type === 'enter') {
        levels = [{ id: FIRST, still: null }];

        return;
      }

      if (type === 'popstate' && delta < 0) {
        const kept = levels.slice(0, Math.max(1, levels.length + delta));

        levels = kept.map((level, i) =>
          i === kept.length - 1 ? { ...level, still: null } : level,
        );

        return;
      }

      const top = levels.at(-1);

      levels = [
        ...levels.slice(0, -1),
        ...(top ? [{ ...top, still: pending }] : []),
        { id: `level-${++counter}`, still: null },
      ];
    },
  };
}
