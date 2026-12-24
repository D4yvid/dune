import type { TransitionConfig } from 'svelte/transition';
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

export type SpringSpec = { response: number; dampingFraction: number };
export type MotionAxis = 'x' | 'y' | 'z';

export const springs = {
  smooth: { response: 0.32, dampingFraction: 1 },
  snappy: { response: 0.35, dampingFraction: 0.85 },
  gentle: { response: 0.55, dampingFraction: 1 },
} satisfies Record<string, SpringSpec>;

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

export const easings = {
  out: 'cubic-bezier(0.215, 0.61, 0.355, 1)',
  inOut: 'cubic-bezier(0.645, 0.045, 0.355, 1)',
  in: 'cubic-bezier(0.4, 0, 1, 1)',
  push: 'cubic-bezier(0.32, 0.72, 0, 1)',
} as const;

export function reducedMotion(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;

  return (
    document.documentElement.dataset.motion === 'reduced' ||
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  );
}

/** Samples a critically or under-damped spring into a CSS `linear()` curve. */
export function springCss(spec: SpringSpec, samples = 36): { duration: number; easing: string } {
  const omega = (2 * Math.PI) / spec.response;
  const zeta = spec.dampingFraction;
  const at = (t: number) => {
    if (zeta < 1) {
      const wd = omega * Math.sqrt(1 - zeta * zeta);

      return (
        1 -
        Math.exp(-zeta * omega * t) * (Math.cos(wd * t) + ((zeta * omega) / wd) * Math.sin(wd * t))
      );
    }

    return 1 - Math.exp(-omega * t) * (1 + omega * t);
  };

  let settle = spec.response;
  for (let t = 3; t > 0; t -= 0.01) {
    if (Math.abs(1 - at(t)) > 0.005) {
      settle = t + 0.01;
      break;
    }
  }
  const points = Array.from({ length: samples + 1 }, (_, i) =>
    Number((i === samples ? 1 : at((i / samples) * settle)).toFixed(4)),
  );

  return { duration: Math.round(settle * 1000), easing: `linear(${points.join(', ')})` };
}

/** Parallax keyframes for the underlying layer when a panel enters or exits along an axis. */
export function belowParallaxKeyframes(axis: MotionAxis): {
  home: Keyframe;
  away: Keyframe;
} {
  if (axis === 'y') {
    return {
      home: {
        transform: 'translate3d(0, 0, 0) scale3d(1, 1, 1)',
        filter: 'brightness(1) blur(0px)',
        opacity: 1,
      },
      away: {
        transform: 'translate3d(0, -3%, 0) scale3d(0.92, 0.92, 1)',
        filter: 'brightness(0.92) blur(4px)',
        opacity: 0.72,
      },
    };
  }

  if (axis === 'z') {
    return {
      home: { transform: 'scale3d(1, 1, 1)', opacity: 1, filter: 'blur(0px)' },
      away: { transform: 'scale3d(0.94, 0.94, 1)', opacity: 0.72, filter: 'blur(4px)' },
    };
  }

  return {
    home: {
      transform: 'translate3d(0, 0, 0)',
      filter: 'brightness(1) blur(0px)',
      opacity: 1,
    },
    away: {
      transform: 'translate3d(-22%, 0, 0)',
      filter: 'brightness(0.92) blur(4px)',
      opacity: 0.72,
    },
  };
}

/** GPU-only directional transition along X, Y, or Z using emphasized easing. */
export function axisTransition(
  _node: Element,
  params: {
    axis?: MotionAxis;
    direction?: 1 | -1;
    blur?: number;
    skip?: boolean;
    duration?: number;
  } = {},
): TransitionConfig {
  if (params.skip || backSlide.slidByBrowser()) return { duration: 0 };

  if (reducedMotion()) {
    return {
      duration: durations.fast,
      easing: easeEmphasized,
      css: (t) => `opacity: ${t}`,
    };
  }

  const axis = params.axis ?? 'x';
  const dir = params.direction ?? 1;
  const duration = params.duration ?? durations.push;
  const maxBlur = params.blur ?? 4;
  const blurRule = (u: number) =>
    maxBlur > 0 ? `; filter: blur(${(u * maxBlur).toFixed(2)}px)` : '';

  const opacityRule = (t: number) => `; opacity: ${(0.75 + 0.25 * t).toFixed(3)}`;

  if (axis === 'y') {
    return {
      duration,
      easing: easeEmphasized,
      css: (t, u) =>
        `transform: translate3d(0, ${u * 100 * dir}%, 0)${opacityRule(t)}${blurRule(u)}`,
    };
  }

  if (axis === 'z') {
    return {
      duration,
      easing: easeEmphasized,
      css: (t, u) => {
        const s = (0.94 + 0.06 * t).toFixed(4);

        return `transform: scale3d(${s}, ${s}, 1)${opacityRule(t)}${blurRule(u)}`;
      },
    };
  }

  return {
    duration,
    easing: easeEmphasized,
    css: (t, u) => `transform: translate3d(${u * 100 * dir}%, 0, 0)${opacityRule(t)}${blurRule(u)}`,
  };
}

export function pushTransition(
  node: Element,
  params: { skip?: boolean; duration?: number } = {},
): TransitionConfig {
  return axisTransition(node, { ...params, axis: 'x' });
}

function springEase(t: number): number {
  if (t <= 0) return 0;

  if (t >= 1) return 1;

  const zeta = 0.84;
  const omega = 14.5;
  const wd = omega * Math.sqrt(1 - zeta * zeta);

  return (
    1 - Math.exp(-zeta * omega * t) * (Math.cos(wd * t) + ((zeta * omega) / wd) * Math.sin(wd * t))
  );
}

/**
 * GPU-only FLIP morph transition from a source DOMRect (`from`) using
 * `clip-path: inset(...)`, `transform: translate3d(...)`, and `opacity`
 * so contents never stretch or squish.
 */
export function morphTransition(
  node: Element,
  params: {
    from?: DOMRect | null;
    fromRadius?: number;
    toRadius?: number;
    duration?: number;
    minOpacity?: number;
    slideOffset?: number;
  } = {},
): TransitionConfig {
  if (backSlide.slidByBrowser()) return { duration: 0 };

  const from = params.from;
  const to = node.getBoundingClientRect();

  if (reducedMotion() || !from || to.height === 0 || to.width === 0) {
    return {
      duration: durations.fast,
      easing: easeEmphasized,
      css: (t) => `opacity: ${t}`,
    };
  }

  const topInsetMax = Math.max(0, to.height - from.height);
  const sideInsetMax = Math.max(0, (to.width - from.width) / 2);
  const dx = from.left + from.width / 2 - (to.left + to.width / 2);
  const dy = from.bottom - to.bottom + (params.slideOffset ?? 0);
  const minOpacity = params.minOpacity ?? 1;
  const fromR = params.fromRadius ?? 0;
  const toR = params.toRadius ?? 0;

  return {
    duration: params.duration ?? 360,
    easing: springEase,
    css: (t, u) => {
      const clampedU = Math.max(0, u);
      const clampedT = Math.min(1, Math.max(0, t));
      const topInset = (topInsetMax * clampedU).toFixed(2);
      const sideInset = (sideInsetMax * clampedU).toFixed(2);
      const curR = (fromR + (toR - fromR) * clampedT).toFixed(2);
      const curDx = (dx * u).toFixed(2);
      const curDy = (dy * u).toFixed(2);
      const opacity = (minOpacity + (1 - minOpacity) * clampedT).toFixed(3);

      return `clip-path: inset(${topInset}px ${sideInset}px 0px ${sideInset}px round ${curR}px); transform: translate3d(${curDx}px, ${curDy}px, 0); opacity: ${opacity}`;
    },
  };
}
