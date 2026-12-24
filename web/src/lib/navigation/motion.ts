import type { TransitionConfig } from 'svelte/transition';
import { poseCss, steppedEasing } from '../motion/pixel.js';
import { backSlide } from './platform.js';

/** Emphasized easing, cubic-bezier(0.2, 0, 0, 1), solved numerically. */
export function easeEmphasized(t: number): number {
  if (t <= 0) return 0;

  if (t >= 1) return 1;

  let lo = 0;
  let hi = 1;
  let s = t;
  for (let i = 0; i < 20; i++) {
    s = (lo + hi) / 2;
    const x = 3 * (1 - s) * (1 - s) * s * 0.2 + s * s * s;

    if (x < t) lo = s;
    else hi = s;
  }

  return 3 * (1 - s) * s * s + s * s * s;
}

export type MotionAxis = 'x' | 'y' | 'z';

export const durations = {
  micro: 100,
  fast: 150,
  exit: 200,
  base: 220,
  modal: 250,
  push: 420,
  enter: 420,
  max: 450,
} as const;

export function reducedMotion(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;

  return (
    document.documentElement.dataset.motion === 'reduced' ||
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  );
}

/**
 * Directional transition along X, Y or Z in pixel motion: the panel moves by
 * whole pixels of its own size, holding each 1/30 s frame (emphasized easing).
 */
export function axisTransition(
  node: Element,
  params: {
    axis?: MotionAxis;
    direction?: 1 | -1;
    skip?: boolean;
    duration?: number;
    /** Fade all the way (0 to 1) instead of the subtle 75% to 100%, for cross-fades. */
    fade?: boolean;
  } = {},
): TransitionConfig {
  if (params.skip || backSlide.slidByBrowser()) return { duration: 0 };

  if (reducedMotion()) {
    return {
      duration: durations.fast,
      easing: steppedEasing(easeEmphasized, durations.fast),
      css: (t) => `opacity: ${t}`,
    };
  }

  const axis = params.axis ?? 'x';
  const dir = params.direction ?? 1;
  const duration = params.duration ?? durations.push;
  const easing = steppedEasing(easeEmphasized, duration);
  const { width, height } = node.getBoundingClientRect();
  const opacity = (t: number) => Number((params.fade ? t : 0.75 + 0.25 * t).toFixed(3));

  if (axis === 'z') {
    return {
      duration,
      easing,
      css: (t) => poseCss({ scale: Number((0.94 + 0.06 * t).toFixed(4)), opacity: opacity(t) }),
    };
  }

  const distance = axis === 'y' ? height : width;

  return {
    duration,
    easing,
    css: (t, u) => {
      const offset = u * distance * dir;

      return poseCss(
        axis === 'y' ? { y: offset, opacity: opacity(t) } : { x: offset, opacity: opacity(t) },
      );
    },
  };
}

export function pushTransition(
  node: Element,
  params: { skip?: boolean; duration?: number } = {},
): TransitionConfig {
  return axisTransition(node, { ...params, axis: 'x' });
}
