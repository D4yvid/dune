/**
 * Pixel motion: every animation in dune is sampled at 30fps, snaps positions
 * to whole pixels, and holds each frame until the next one. Nothing tweens
 * between frames, so things teleport between valid pixels like a sprite
 * instead of gliding through fractional positions.
 */
export const PIXEL_FPS = 30;

/** Where an element sits in one frame. Positions are in CSS pixels. */
export type Pose = { x?: number; y?: number; scale?: number; opacity?: number };

/** A whole pixel, never -0. */
export function px(value: number): number {
  return Math.round(value) + 0;
}

/** How many 1/30 s frames fit in `durationMs` (at least one). */
export function frameCount(durationMs: number): number {
  return Math.max(1, Math.round((durationMs * PIXEL_FPS) / 1000));
}

/** Wraps an easing so its progress holds still for each frame, then jumps. */
export function steppedEasing(easing: (t: number) => number, durationMs: number) {
  const frames = frameCount(durationMs);

  return (t: number): number => (t >= 1 ? 1 : easing(Math.floor(t * frames) / frames));
}

/** The pose as a CSS transform, positions snapped to whole pixels. */
export function poseTransform(pose: Pose): string {
  const scale = pose.scale === undefined ? '' : ` scale(${pose.scale})`;

  return `translate3d(${px(pose.x ?? 0)}px, ${px(pose.y ?? 0)}px, 0)${scale}`;
}

/** The pose as a CSS declaration list, for Svelte transitions. */
export function poseCss(pose: Pose): string {
  const opacity = pose.opacity === undefined ? '' : `; opacity: ${pose.opacity}`;

  return `transform: ${poseTransform(pose)}${opacity}`;
}

/** The pose as one held Web Animations keyframe. */
function poseKeyframe(pose: Pose): Keyframe {
  const frame: Keyframe = { transform: poseTransform(pose), easing: 'step-end' };

  if (pose.opacity !== undefined) frame.opacity = pose.opacity;

  return frame;
}

/** Samples `sample(progress)` once per frame, from 0 to 1 inclusive. */
export function pixelKeyframes(sample: (progress: number) => Pose, durationMs: number): Keyframe[] {
  const frames = frameCount(durationMs);

  return Array.from({ length: frames + 1 }, (_, frame) => poseKeyframe(sample(frame / frames)));
}

/** Plays a sampled pixel animation; null where the Web Animations API is missing. */
export function pixelAnimate(
  element: Element,
  sample: (progress: number) => Pose,
  durationMs: number,
  options: Omit<KeyframeAnimationOptions, 'duration' | 'easing'> = {},
): Animation | null {
  if (typeof element.animate !== 'function') return null;

  return element.animate(pixelKeyframes(sample, durationMs), { duration: durationMs, ...options });
}

/** Blends two poses; `t` is eased progress from 0 to 1. */
export function mixPose(from: Pose, to: Pose, t: number): Pose {
  const mix = (a: number | undefined, b: number | undefined, rest: number) =>
    (a ?? rest) + ((b ?? rest) - (a ?? rest)) * t;

  return {
    x: mix(from.x, to.x, 0),
    y: mix(from.y, to.y, 0),
    scale: mix(from.scale, to.scale, 1),
    opacity: mix(from.opacity, to.opacity, 1),
  };
}
