/**
 * The phone's stack of pushed pages, one level per history entry. Each forward step from a pushed
 * page pushes a level, so it slides in and the back gesture pulls it away over the page before it;
 * going back pops levels. The side column opened as a page (`aside`) is a level of its own, on a
 * shallow history entry of the same page. Only the top page, and an aside right on top of it, are
 * live: a level below holds a still copy of how it looked, which the back gesture uncovers, and
 * turns live again once history brings it back.
 */
export type Level = { id: string; still: Node | null; aside?: boolean };

let counter = 0;

/** The first level keeps one id, the wide screen's too, so a rotation keeps its page mounted. */
const FIRST = 'center';

/** A still copy of what shows, without the marks that find what is live. */
function clone(el: Element | null): Node | null {
  const copy = el?.cloneNode(true) ?? null;

  if (copy instanceof Element) {
    copy.removeAttribute('data-live');
    for (const marked of copy.querySelectorAll('[data-live]')) marked.removeAttribute('data-live');
  }

  return copy;
}

export function routeStack() {
  let levels = $state<Level[]>([]);
  let pending: Node | null = null;
  let pendingPage: Node | null = null;

  /** Levels from the bottom up to `count`, the new top and the page under an aside live again. */
  const popTo = (count: number) => {
    const kept = levels.slice(0, Math.max(1, count));
    const top = kept.length - 1;
    const live = kept[top]?.aside ? top - 1 : top;

    levels = kept.map((level, i) => (i >= live ? { ...level, still: null } : level));
  };

  /** A forward step: what showed turns into still copies, under a new live level. */
  const push = () => {
    const top = levels.at(-1);
    const under = top?.aside ? levels.at(-2) : undefined;
    const rest = levels.slice(0, under ? -2 : -1);
    const stills = [
      ...(under ? [{ ...under, still: pendingPage }] : []),
      ...(top ? [{ ...top, still: pending }] : []),
    ];

    levels = [...rest, ...stills, { id: `level-${++counter}`, still: null }];
  };

  return {
    get levels() {
      return levels;
    },
    /** Before leaving: still copies of what shows on top, and of the page under it when that is an aside. */
    keep(top: Element | null, page: Element | null = null) {
      pending = clone(top);
      pendingPage = clone(page);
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
        popTo(levels.length + delta);

        return;
      }

      push();
    },
    /** The side column opened over the top page. */
    openAside() {
      if (levels.at(-1)?.aside) return;

      const base = levels.length > 0 ? levels : [{ id: FIRST, still: null }];

      levels = [...base, { id: `aside-${++counter}`, still: null, aside: true }];
    },
    /** The side column closed: back on the page under it. */
    closeAside() {
      if (levels.at(-1)?.aside) popTo(levels.length - 1);
    },
  };
}
