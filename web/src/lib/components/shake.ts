import { PIXEL_FPS, pixelAnimate, pixelKeyframes } from '../motion/pixel.ts';

const AMPLITUDE_PX = 9.6;
/** 14 frames at 30fps, so every frame lasts exactly 1/30 s. */
const DURATION_MS = (14 * 1000) / PIXEL_FPS;
const OSCILLATIONS_PER_S = 7;
const DECAY = 5;

/** macOS-style "no": a side-to-side shake that dies down, teleporting between whole pixels. */
function offset(progress: number): number {
  if (progress <= 0 || progress >= 1) return 0;

  const t = (progress * DURATION_MS) / 1000;

  return -AMPLITUDE_PX * Math.exp(-DECAY * t) * Math.sin(2 * Math.PI * OSCILLATIONS_PER_S * t);
}

export function shakeFrames(): Keyframe[] {
  return pixelKeyframes((progress) => ({ x: offset(progress) }), DURATION_MS);
}

function prefersReducedMotion(): boolean {
  return typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/** Shakes `element` once; a new call restarts it. Does nothing under reduced motion. */
export function shake(element: HTMLElement): void {
  if (prefersReducedMotion()) return;

  pixelAnimate(element, (progress) => ({ x: offset(progress) }), DURATION_MS);
}
