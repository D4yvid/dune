import { mixPose, type Pose, pixelAnimate, poseTransform } from '../motion/pixel.js';
import { easeEmphasized } from './motion.js';

export type PredictiveBackFrame = {
  raw: number;
  /** The outgoing screen. */
  top: Pose;
  /** The screen it returns to. */
  below: Pose;
  topY: number;
};

const PHASE2_START = 0.4;
const MAX_Y_OFFSET_PX = 28;

/**
 * Two-phase predictive back, in whole pixels (rendering snaps positions):
 * - Phase 1 (0% -> 40%): the outgoing screen shrinks a little, following the
 *   finger's height; the destination stays hidden.
 * - Phase 2 (40% -> 100%): the outgoing screen slides right and fades while
 *   the destination comes in from the left and scales up.
 */
export function computePredictiveBack(
  dx: number,
  width: number,
  clientY?: number,
  height?: number,
): PredictiveBackFrame {
  const raw = Math.max(0, Math.min(1, dx / Math.max(1, width)));
  const h = height && height > 0 ? height : 1;
  const centerY = h / 2;
  const normalizedY =
    clientY === undefined ? 0 : Math.max(-1, Math.min(1, (clientY - centerY) / centerY));

  const topY = normalizedY * MAX_Y_OFFSET_PX * Math.min(1, raw / PHASE2_START);

  if (raw <= PHASE2_START) {
    const p1 = 1 - (1 - raw / PHASE2_START) ** 1.3;

    return {
      raw,
      top: { x: -p1 * 12, y: topY, scale: 1 - p1 * 0.08, opacity: 1 - p1 * 0.28 },
      below: { x: -30, y: topY * 0.25, scale: 0.92, opacity: 0 },
      topY,
    };
  }

  const p2 = (raw - PHASE2_START) / (1 - PHASE2_START);

  return {
    raw,
    top: {
      x: -12 + p2 * 48,
      y: topY,
      scale: 0.92 - p2 * 0.02,
      opacity: Math.max(0, 0.72 * (1 - p2 * 1.4)),
    },
    below: {
      x: -30 * (1 - p2),
      y: topY * 0.25 * (1 - p2),
      scale: 0.92 + 0.08 * p2,
      opacity: Math.min(1, p2),
    },
    topY,
  };
}

function applyPose(el: HTMLElement, pose: Pose, origin: string): void {
  el.style.transformOrigin = origin;
  el.style.transform = poseTransform(pose);
  el.style.opacity = String(pose.opacity ?? 1);
  el.style.overflow = 'hidden';
}

const TOP_ORIGIN = 'right calc(50% - 32px)';
const BELOW_ORIGIN = 'center calc(50% - 32px)';

export function applyPredictiveBackFrame(
  topEl: HTMLElement,
  belowEl: HTMLElement | null,
  frame: PredictiveBackFrame,
): void {
  applyPose(topEl, frame.top, TOP_ORIGIN);

  if (belowEl) applyPose(belowEl, frame.below, BELOW_ORIGIN);
}

function clearPose(el: HTMLElement | null): void {
  if (!el) return;

  el.style.transformOrigin = '';
  el.style.transform = '';
  el.style.opacity = '';
  el.style.overflow = '';
}

export function clearPredictiveBackStyles(
  topEl: HTMLElement | null,
  belowEl: HTMLElement | null,
): void {
  clearPose(topEl);
  clearPose(belowEl);
}

const REST: Pose = { x: 0, y: 0, scale: 1, opacity: 1 };

/** Finishes the gesture in held whole-pixel frames: pop away, or spring back. */
export function settlePredictiveBack(
  topEl: HTMLElement,
  belowEl: HTMLElement | null,
  frame: PredictiveBackFrame,
  shouldPop: boolean,
): Promise<void> {
  const duration = shouldPop ? 240 : 220;
  const topTo: Pose = shouldPop ? { x: 36, y: frame.topY, scale: 0.9, opacity: 0 } : REST;
  const belowTo: Pose = shouldPop ? REST : { x: -30, y: 0, scale: 0.92, opacity: 0 };
  const play = (el: HTMLElement, from: Pose, to: Pose) =>
    pixelAnimate(el, (p) => mixPose(from, to, easeEmphasized(p)), duration, { fill: 'forwards' });

  const topAnim = play(topEl, frame.top, topTo);
  const belowAnim = belowEl ? play(belowEl, frame.below, belowTo) : null;
  const finished = Promise.all([topAnim?.finished, belowAnim?.finished]);

  return finished
    .catch(() => {})
    .then(() => {
      if (!shouldPop) topAnim?.cancel();

      belowAnim?.cancel();
      clearPredictiveBackStyles(shouldPop ? null : topEl, belowEl);
    });
}
