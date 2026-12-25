import { describe, expect, test, vi } from 'vitest';
import { poseTransform } from '../motion/pixel';
import { axisTransition, easeEmphasized } from './motion';
import { decideAxis, rubberBand, Velocity } from './physics';
import { backSlides, hasNativeBack } from './platform';
import { computePredictiveBack, settlePredictiveBack } from './predictive-back';
import { mirrorStack } from './stack-history';
import { swipeOffset } from './swipe-back';

describe('navigation/physics', () => {
  test('decideAxis waits below slop and locks dominant axis', () => {
    expect(decideAxis(2, 3, 6)).toBeNull();
    expect(decideAxis(10, 4, 6)).toBe('x');
    expect(decideAxis(4, -12, 6)).toBe('y');
  });

  test('rubberBand passes through within limit and damps beyond limit', () => {
    expect(rubberBand(40, 100)).toBe(40);
    const damped = rubberBand(200, 100);
    expect(damped).toBeGreaterThan(100);
    expect(damped).toBeLessThan(200);
  });

  test('Velocity estimates px/ms over sliding window', () => {
    const v = new Velocity(100);
    v.push(0, 0);
    v.push(50, 50);
    expect(v.get()).toBeCloseTo(1, 3);
    v.reset();
    expect(v.get()).toBe(0);
  });
});

describe('navigation/platform', () => {
  test('hasNativeBack is false on iOS (history disabled) and true elsewhere', () => {
    expect(hasNativeBack({ ios: true, standalone: true })).toBe(false);
    expect(hasNativeBack({ ios: true, standalone: false })).toBe(false);
    expect(hasNativeBack({ ios: false, standalone: true })).toBe(true);
    expect(hasNativeBack({ ios: false, standalone: false })).toBe(true);
  });

  test('backSlides distinguishes iOS native back from app-driven pop', () => {
    const tracker = backSlides();
    tracker.popped(1000, { ios: true, standalone: false });
    expect(tracker.slidByBrowser(1100)).toBe(true);
    expect(tracker.slidByBrowser(1500)).toBe(false);

    tracker.popped(1600, { ios: true, standalone: true });
    expect(tracker.slidByBrowser(1700)).toBe(true);

    tracker.ownBack(2000);
    expect(tracker.slidByBrowser(2000)).toBe(false);
    tracker.popped(2050, { ios: true, standalone: false });
    expect(tracker.slidByBrowser(2100)).toBe(false);
  });
});

describe('navigation/stack-history', () => {
  test('mirrorStack pushes and pops depths consistently', () => {
    const ops: string[] = [];
    const popped: number[] = [];
    const mirror = mirrorStack(
      {
        push: (d) => ops.push(`push:${d}`),
        replace: (d) => ops.push(`replace:${d}`),
        go: (delta) => ops.push(`go:${delta}`),
      },
      (d) => popped.push(d),
    );

    mirror.pushed(1);
    mirror.pop(1);
    mirror.sync(0, 1);

    expect(ops).toEqual(['push:1', 'go:-1']);
    expect(popped).toEqual([0]);
  });
});

describe('navigation/predictive-back', () => {
  const pixelFrame = /^translate3d\(-?\d+px, -?\d+px, 0\)( scale\([\d.]+\))?$/;

  test('moves both screens in whole pixels, with no blur or rounding', () => {
    for (const dx of [0, 37, 141, 263, 400]) {
      const frame = computePredictiveBack(dx, 400, 133, 800);

      expect(poseTransform(frame.top)).toMatch(pixelFrame);
      expect(poseTransform(frame.below)).toMatch(pixelFrame);
      expect(frame).not.toHaveProperty('topBlur');
      expect(frame).not.toHaveProperty('topRadius');
    }
  });

  test('keeps the destination hidden through 40%, then hands off', () => {
    const start = computePredictiveBack(0, 400, 400, 800);
    expect(start.raw).toBe(0);
    expect(start.top.opacity).toBe(1);
    expect(start.below.opacity).toBe(0);
    expect(start.topY).toBe(0);

    const phase1Up = computePredictiveBack(140, 400, 100, 800);
    expect(phase1Up.top.opacity).toBeLessThan(1);
    expect(phase1Up.below.opacity).toBe(0);
    expect(phase1Up.topY).toBeLessThan(0);

    const phase2Down = computePredictiveBack(280, 400, 700, 800);
    expect(phase2Down.below.opacity).toBeGreaterThan(0);
    expect(phase2Down.topY).toBeGreaterThan(0);

    const end = computePredictiveBack(400, 400, 400, 800);
    expect(end.raw).toBe(1);
    expect(end.below.opacity).toBeCloseTo(1, 3);
    expect(end.top.opacity).toBe(0);
  });

  test('settles in held whole-pixel frames', async () => {
    const top = document.createElement('div');
    const animate = vi.fn((_frames: Keyframe[], _options?: KeyframeAnimationOptions) => ({
      finished: Promise.resolve(),
      cancel: () => {},
    }));

    Object.defineProperty(top, 'animate', { value: animate });

    await settlePredictiveBack(top, null, computePredictiveBack(141, 400, 133, 800), true);

    const frames = animate.mock.calls[0]?.[0] ?? [];
    expect(frames.length).toBeGreaterThan(1);
    for (const frame of frames) {
      expect(frame.transform).toMatch(pixelFrame);
      expect(frame.easing).toBe('step-end');
    }
  });
});

describe('navigation/axisTransition', () => {
  function node(width: number, height: number) {
    const el = document.createElement('div');
    el.getBoundingClientRect = () => DOMRect.fromRect({ width, height });

    return el;
  }

  test('slides in whole pixels of the panel size, without blur', () => {
    const config = axisTransition(node(401, 300), { axis: 'x' });
    const css = config.css?.(0.5, 0.5) ?? '';

    expect(css).toContain('translate3d(201px, 0px, 0)');
    expect(css).not.toContain('blur');
    expect(axisTransition(node(401, 301), { axis: 'y' }).css?.(0.5, 0.5)).toContain(
      'translate3d(0px, 151px, 0)',
    );
  });

  test('holds each 1/30 s frame instead of easing through it', () => {
    const config = axisTransition(node(400, 300), { axis: 'x', duration: 300 });

    expect(config.easing?.(0.05)).toBe(0);
    // 300ms is 9 frames: 0.12 and 0.2 fall in the same frame, 0.25 in the next.
    expect(config.easing?.(0.12)).toBe(config.easing?.(0.2));
    expect(config.easing?.(0.25)).toBeGreaterThan(config.easing?.(0.2) ?? 1);
  });
});

describe('navigation/axisTransition fade', () => {
  test('with fade, opacity runs the whole way, so in and out cross-fade', () => {
    const el = document.createElement('div');
    el.getBoundingClientRect = () => DOMRect.fromRect({ width: 400, height: 300 });
    const config = axisTransition(el, { axis: 'x', fade: true });

    expect(config.css?.(0, 1)).toContain('opacity: 0');
    expect(config.css?.(0.5, 0.5)).toContain('opacity: 0.5');
    expect(config.css?.(1, 0)).toContain('opacity: 1');
  });
});

describe('navigation/swipe-back', () => {
  test('follows the finger in whole pixels, clamped to the panel', () => {
    expect(swipeOffset(37.6, 400)).toBe(38);
    expect(swipeOffset(-12, 400)).toBe(0);
    expect(swipeOffset(900, 400)).toBe(400);
  });
});

describe('navigation/motion easeEmphasized', () => {
  test('starts at 0, ends at 1, rises monotonically and decelerates', () => {
    expect(easeEmphasized(0)).toBe(0);
    expect(easeEmphasized(1)).toBe(1);
    let prev = 0;
    for (let i = 1; i <= 20; i++) {
      const y = easeEmphasized(i / 20);
      expect(y).toBeGreaterThanOrEqual(prev);
      prev = y;
    }

    expect(easeEmphasized(0.5)).toBeGreaterThan(0.8);
  });
});
