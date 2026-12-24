import type { Attachment } from 'svelte/attachments';
import { drag } from './drag.js';
import { backSlide, hasNativeBack } from './platform.js';

export type SwipeBackOptions = {
  onBack: () => void;
  /** 'auto' enables only when the platform lacks native edge-swipe (iOS standalone PWA). */
  mode?: 'auto' | 'always';
  /** Left-edge activation zone in pixels. Defaults to 28. */
  edge?: number;
  disabled?: () => boolean;
};

/**
 * Attaches an interactive 1:1 left-edge swipe-back gesture to a detail view
 * container, matching iOS standalone PWA navigation physics.
 */
export function swipeBack(options: SwipeBackOptions): Attachment<HTMLElement> {
  const mode = options.mode ?? 'auto';
  const edge = options.edge ?? 28;

  return (el) => {
    let width = 1;

    const resetStyles = (animate: boolean) => {
      if (animate) {
        el.style.transition =
          'transform 220ms cubic-bezier(0.22, 1, 0.36, 1), opacity 220ms ease-out';

        el.style.transform = 'translate3d(0, 0, 0)';
        el.style.opacity = '1';
        window.setTimeout(() => {
          el.style.transition = '';
          el.style.transform = '';
          el.style.opacity = '';
        }, 230);

        return;
      }

      el.style.transition = '';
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
        el.style.transition = 'none';
      },
      move: ({ dx }) => {
        const clamped = Math.max(0, Math.min(dx, width));
        const progress = clamped / width;
        el.style.transform = `translate3d(${clamped}px, 0, 0)`;
        el.style.opacity = `${(1 - 0.25 * progress).toFixed(3)}`;
      },
      end: ({ dx, velocity, cancelled }) => {
        const shouldPop = !cancelled && (dx > width * 0.35 || velocity > 0.45);

        if (!shouldPop) {
          resetStyles(true);

          return;
        }

        el.style.transition = 'transform 180ms cubic-bezier(0.22, 1, 0.36, 1), opacity 180ms ease';
        el.style.transform = `translate3d(${width}px, 0, 0)`;
        el.style.opacity = '0.2';
        backSlide.ownBack();
        window.setTimeout(() => {
          resetStyles(false);
          options.onBack();
        }, 160);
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
