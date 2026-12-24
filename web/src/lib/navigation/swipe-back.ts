import type { Attachment } from 'svelte/attachments';
import { pixelAnimate, px } from '../motion/pixel.js';
import { drag } from './drag.js';
import { easeEmphasized } from './motion.js';
import { backSlide, hasNativeBack } from './platform.js';

export type SwipeBackOptions = {
  onBack: () => void;
  /** 'auto' enables only when the platform lacks native edge-swipe (iOS standalone PWA). */
  mode?: 'auto' | 'always';
  /** Left-edge activation zone in pixels. Defaults to 28. */
  edge?: number;
  disabled?: () => boolean;
};

/** How far the panel follows the finger: whole pixels, within the panel. */
export function swipeOffset(dx: number, width: number): number {
  return px(Math.max(0, Math.min(dx, width)));
}

/** Plays the panel from `fromX` to `toX` in held whole-pixel frames. */
function slide(el: HTMLElement, fromX: number, toX: number, toOpacity: number, ms: number) {
  const fromOpacity = Number(el.style.opacity || 1);

  return pixelAnimate(
    el,
    (p) => {
      const t = easeEmphasized(p);

      return { x: fromX + (toX - fromX) * t, opacity: fromOpacity + (toOpacity - fromOpacity) * t };
    },
    ms,
    { fill: 'forwards' },
  );
}

/**
 * Attaches an interactive 1:1 left-edge swipe-back gesture to a detail view
 * container, matching iOS standalone PWA navigation physics.
 */
export function swipeBack(options: SwipeBackOptions): Attachment<HTMLElement> {
  const mode = options.mode ?? 'auto';
  const edge = options.edge ?? 28;

  return (el) => {
    let width = 1;
    let offset = 0;

    const clear = () => {
      for (const animation of el.getAnimations?.() ?? []) animation.cancel();
      el.style.transform = '';
      el.style.opacity = '';
    };

    const attach = drag({
      axis: 'x',
      edge,
      disabled: () => {
        if (options.disabled?.()) return true;

        return mode === 'auto' && hasNativeBack();
      },
      accepts: (dir) => dir === 1,
      start: () => {
        width = Math.max(1, el.clientWidth);
        clear();
      },
      move: ({ dx }) => {
        offset = swipeOffset(dx, width);
        const progress = offset / width;
        el.style.transform = `translate3d(${offset}px, 0, 0)`;
        el.style.opacity = `${(1 - 0.25 * progress).toFixed(3)}`;
      },
      end: ({ dx, velocity, cancelled }) => {
        const shouldPop = !cancelled && (dx > width * 0.35 || velocity > 0.45);

        if (!shouldPop) {
          void slide(el, offset, 0, 1, 220)?.finished.then(clear, clear);

          return;
        }

        backSlide.ownBack();
        const done = () => {
          clear();
          options.onBack();
        };

        const animation = slide(el, offset, width, 0.2, 180);

        if (animation) void animation.finished.then(done, done);
        else done();
      },
    });

    return attach(el);
  };
}

/**
 * Mirrors an in-page mobile detail view to browser history so native Safari/Android
 * back gestures close the detail view instead of leaving the route.
 */
export function createDetailHistory(onPop: () => void) {
  let pushed = false;

  const onPopState = () => {
    if (!pushed) return;

    pushed = false;
    onPop();
  };

  return {
    sync(open: boolean) {
      if (open && !pushed) {
        pushed = true;
        window.history.pushState({ detailOverlay: true }, '');
      } else if (!open && pushed) {
        pushed = false;
      }
    },
    close() {
      if (pushed) {
        pushed = false;
        window.history.back();
      }

      onPop();
    },
    mount() {
      window.addEventListener('popstate', onPopState);

      return () => window.removeEventListener('popstate', onPopState);
    },
  };
}
