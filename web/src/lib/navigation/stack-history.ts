import { backSlide } from './platform.js';

export type StackHistory = {
  push: (depth: number) => void;
  replace: (depth: number) => void;
  go?: (delta: number) => void;
};

/**
 * Mirrors a ViewStack depth into the browser History API. The caller injects
 * SvelteKit's pushState/replaceState so this module never imports `$app/*`.
 */
export function mirrorStack(
  history: StackHistory,
  popTo: (depth: number) => void,
): {
  pushed(depth: number): void;
  pop(count?: number, ondone?: () => void): void;
  sync(historyDepth: number, stackDepth: number): void;
} {
  const go = (delta: number) => {
    if (delta < 0) backSlide.ownBack();

    return history.go ? history.go(delta) : globalThis.history.go(delta);
  };

  let first = true;
  let depth = 0;
  let pending: { target: number; ondone?: () => void } | null = null;

  function finish(historyDepth: number): void {
    if (pending && historyDepth <= pending.target) {
      const { ondone } = pending;
      pending = null;
      ondone?.();
    }
  }

  return {
    pushed(nextDepth) {
      depth = nextDepth;
      pending = null;
      history.push(nextDepth);
    },
    pop(count = 1, ondone) {
      if (pending) return;

      if (depth === 0) {
        ondone?.();

        return;
      }

      const steps = Math.min(count, depth);
      pending = { target: depth - steps, ondone };
      go(-steps);
    },
    sync(historyDepth, stackDepth) {
      if (first) {
        first = false;

        if (stackDepth === 0 && historyDepth > 0) {
          depth = 0;
          history.replace(0);

          return;
        }
      }

      depth = historyDepth;

      if (historyDepth > stackDepth) {
        go(stackDepth - historyDepth);

        return;
      }

      if (historyDepth < stackDepth) popTo(historyDepth);

      finish(historyDepth);
    },
  };
}
