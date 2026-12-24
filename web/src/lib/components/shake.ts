/** Sampled at 30fps; each sample snaps to a whole pixel and holds until the next. */
export const SHAKE_FPS = 30;

/** Peak of the envelope; the first sampled swing lands on 8px. */
const AMPLITUDE_PX = 9.6;
const DURATION_S = 0.45;
const OSCILLATIONS_PER_S = 7;
const DECAY = 5;

/** macOS-style "no": a side-to-side shake that dies down, teleporting between whole pixels. */
export function shakeFrames(): Keyframe[] {
  const count = Math.round(DURATION_S * SHAKE_FPS);
  const offsets = Array.from({ length: count + 1 }, (_, frame) => {
    const t = frame / SHAKE_FPS;
    const wave = Math.sin(2 * Math.PI * OSCILLATIONS_PER_S * t);
    const px = Math.round(-AMPLITUDE_PX * Math.exp(-DECAY * t) * wave);

    return frame === 0 || frame === count ? 0 : px + 0;
  });

  return offsets.map((px) => ({ transform: `translateX(${px}px)`, easing: 'step-end' }));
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
