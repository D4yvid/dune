export type PredictiveBackFrame = {
  raw: number;
  topTransform: string;
  topOpacity: number;
  topRadius: number;
  topBlur: number;
  topY: number;
  belowTransform: string;
  belowOpacity: number;
  belowBlur: number;
  belowRadius: number;
};

const M3_EMPHASIZED_DECEL = 'cubic-bezier(0.05, 0.7, 0.1, 1)';
const BLUR_START = 0.3;
const PHASE2_START = 0.4;
const MAX_Y_OFFSET_PX = 28;
const MAX_TOP_BLUR_PX = 2;
const MAX_BELOW_BLUR_PX = 3;

/**
 * Computes Android Material 3 two-phase Predictive Back transforms:
 * - Phase 1 (0% -> 40%): outgoing screen shrinks centered over a shared surface,
 *   offset vertically by finger Y relative to screen center; blur ramps in from 30%.
 * - Phase 2 (40% -> 100%): Shared Axis X handoff — outgoing slides right & blurs to 2px,
 *   while destination enters from the left scaling up and sharpening from 3px blur to 0px.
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

  const yWeight = Math.min(1, raw / PHASE2_START);
  const topY = normalizedY * MAX_Y_OFFSET_PX * yWeight;
  const topBlur = raw <= BLUR_START ? 0 : ((raw - BLUR_START) / (1 - BLUR_START)) * MAX_TOP_BLUR_PX;

  if (raw <= PHASE2_START) {
    const p1 = 1 - (1 - raw / PHASE2_START) ** 1.3;
    const topX = -p1 * 12;
    const topScale = 1 - p1 * 0.08;
    const topOpacity = 1 - p1 * 0.28;
    const topRadius = p1 * 28;

    return {
      raw,
      topTransform: `translate3d(${topX.toFixed(2)}px, ${topY.toFixed(2)}px, 0) scale(${topScale.toFixed(4)})`,
      topOpacity,
      topRadius,
      topBlur,
      topY,
      belowTransform: `translate3d(-30px, ${(topY * 0.25).toFixed(2)}px, 0) scale(0.9200)`,
      belowOpacity: 0,
      belowBlur: MAX_BELOW_BLUR_PX,
      belowRadius: 28,
    };
  }

  const p2 = (raw - PHASE2_START) / (1 - PHASE2_START);
  const topX = -12 + p2 * 48;
  const topScale = 0.92 - p2 * 0.02;
  const topOpacity = Math.max(0, 0.72 * (1 - p2 * 1.4));

  const belowX = -30 * (1 - p2);
  const belowY = topY * 0.25 * (1 - p2);
  const belowScale = 0.92 + 0.08 * p2;
  const belowOpacity = Math.min(1, p2);
  const belowBlur = MAX_BELOW_BLUR_PX * (1 - p2);
  const belowRadius = 28 * (1 - p2);

  return {
    raw,
    topTransform: `translate3d(${topX.toFixed(2)}px, ${topY.toFixed(2)}px, 0) scale(${topScale.toFixed(4)})`,
    topOpacity,
    topRadius: 28,
    topBlur,
    topY,
    belowTransform: `translate3d(${belowX.toFixed(2)}px, ${belowY.toFixed(2)}px, 0) scale(${belowScale.toFixed(4)})`,
    belowOpacity,
    belowBlur,
    belowRadius,
  };
}

export function applyPredictiveBackFrame(
  topEl: HTMLElement,
  belowEl: HTMLElement | null,
  frame: PredictiveBackFrame,
): void {
  topEl.style.transformOrigin = 'right calc(50% - 32px)';
  topEl.style.transform = frame.topTransform;
  topEl.style.opacity = frame.topOpacity.toFixed(3);
  topEl.style.borderRadius = `${frame.topRadius.toFixed(1)}px`;
  topEl.style.overflow = 'hidden';
  topEl.style.filter = frame.topBlur > 0.05 ? `blur(${frame.topBlur.toFixed(2)}px)` : '';

  if (belowEl) {
    belowEl.style.transformOrigin = 'center calc(50% - 32px)';
    belowEl.style.transform = frame.belowTransform;
    belowEl.style.opacity = frame.belowOpacity.toFixed(3);
    belowEl.style.borderRadius = `${frame.belowRadius.toFixed(1)}px`;
    belowEl.style.overflow = 'hidden';
    belowEl.style.filter = frame.belowBlur > 0.05 ? `blur(${frame.belowBlur.toFixed(2)}px)` : '';
  }
}

export function clearPredictiveBackStyles(
  topEl: HTMLElement | null,
  belowEl: HTMLElement | null,
): void {
  if (topEl) {
    topEl.style.transformOrigin = '';
    topEl.style.transform = '';
    topEl.style.opacity = '';
    topEl.style.borderRadius = '';
    topEl.style.overflow = '';
    topEl.style.filter = '';
  }

  if (belowEl) {
    belowEl.style.transformOrigin = '';
    belowEl.style.transform = '';
    belowEl.style.opacity = '';
    belowEl.style.borderRadius = '';
    belowEl.style.overflow = '';
    belowEl.style.filter = '';
  }
}

export function settlePredictiveBack(
  topEl: HTMLElement,
  belowEl: HTMLElement | null,
  frame: PredictiveBackFrame,
  shouldPop: boolean,
): Promise<void> {
  const duration = shouldPop ? 240 : 220;
  const opts: KeyframeAnimationOptions = {
    duration,
    easing: M3_EMPHASIZED_DECEL,
    fill: 'forwards',
  };

  const topAnim = topEl.animate(
    [
      {
        transform: frame.topTransform,
        opacity: frame.topOpacity,
        borderRadius: `${frame.topRadius.toFixed(1)}px`,
        filter: `blur(${frame.topBlur.toFixed(2)}px)`,
      },
      shouldPop
        ? {
            transform: `translate3d(36px, ${frame.topY.toFixed(2)}px, 0) scale(0.90)`,
            opacity: 0,
            borderRadius: '28px',
            filter: `blur(${MAX_TOP_BLUR_PX}px)`,
          }
        : {
            transform: 'translate3d(0, 0, 0) scale(1)',
            opacity: 1,
            borderRadius: '0px',
            filter: 'blur(0px)',
          },
    ],
    opts,
  );

  const belowAnim = belowEl?.animate(
    [
      {
        transform: frame.belowTransform,
        opacity: frame.belowOpacity,
        borderRadius: `${frame.belowRadius.toFixed(1)}px`,
        filter: `blur(${frame.belowBlur.toFixed(2)}px)`,
      },
      shouldPop
        ? {
            transform: 'translate3d(0, 0, 0) scale(1)',
            opacity: 1,
            borderRadius: '0px',
            filter: 'blur(0px)',
          }
        : {
            transform: 'translate3d(-30px, 0, 0) scale(0.92)',
            opacity: 0,
            borderRadius: '28px',
            filter: `blur(${MAX_BELOW_BLUR_PX}px)`,
          },
    ],
    opts,
  );

  const finished = belowAnim
    ? Promise.all([topAnim.finished, belowAnim.finished])
    : topAnim.finished;

  return finished
    .catch(() => {})
    .then(() => {
      if (!shouldPop) {
        topAnim.cancel();
      }

      belowAnim?.cancel();
      clearPredictiveBackStyles(shouldPop ? null : topEl, belowEl);
    });
}
