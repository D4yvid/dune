/** The shake runs like a sprite: whole-pixel steps, each held for one frame. */
export const SHAKE_FPS = 15;

/** macOS-style "no": a side-to-side shake that dies down. Whole pixels only. */
const OFFSETS = [0, -8, 8, -6, 6, -3, 3, 0];

export function shakeFrames(): Keyframe[] {
  return OFFSETS.map((px) => ({ transform: `translateX(${px}px)`, easing: 'step-end' }));
}

function prefersReducedMotion(): boolean {
  return typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/** Shakes `element` once; a new call restarts it. Does nothing under reduced motion. */
export function shake(element: HTMLElement): void {
  if (prefersReducedMotion() || typeof element.animate !== 'function') return;

  const frames = shakeFrames();

  element.animate(frames, { duration: ((frames.length - 1) * 1000) / SHAKE_FPS });
}
