import { describe, expect, test } from 'vitest';
import { easeEmphasized } from './motion';
import { decideAxis, rubberBand, Velocity } from './physics';
import { backSlides, hasNativeBack } from './platform';
import { computePredictiveBack } from './predictive-back';
import { mirrorStack } from './stack-history';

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
  test('keeps destination hidden through 40%, blurs outgoing from 30%->100%, and sharpens incoming 3px->0', () => {
    const start = computePredictiveBack(0, 400, 400, 800);
    expect(start.raw).toBe(0);
    expect(start.topOpacity).toBe(1);
    expect(start.belowOpacity).toBe(0);
    expect(start.topBlur).toBe(0);
    expect(start.belowBlur).toBe(3);
    expect(start.topY).toBe(0);

    const phase1Up = computePredictiveBack(140, 400, 100, 800);
    expect(phase1Up.raw).toBeCloseTo(0.35, 3);
    expect(phase1Up.topOpacity).toBeLessThan(1);
    expect(phase1Up.topRadius).toBeGreaterThan(10);
    expect(phase1Up.belowOpacity).toBe(0);
    expect(phase1Up.topBlur).toBeGreaterThan(0);
    expect(phase1Up.belowBlur).toBe(3);
    expect(phase1Up.topY).toBeLessThan(0);

    const phase2Down = computePredictiveBack(280, 400, 700, 800);
    expect(phase2Down.raw).toBeCloseTo(0.7, 3);
    expect(phase2Down.belowOpacity).toBeGreaterThan(0);
    expect(phase2Down.topBlur).toBeGreaterThan(phase1Up.topBlur);
    expect(phase2Down.belowBlur).toBeLessThan(3);
    expect(phase2Down.belowBlur).toBeGreaterThan(0);
    expect(phase2Down.belowRadius).toBeGreaterThan(0);
    expect(phase2Down.belowRadius).toBeLessThan(28);
    expect(phase2Down.topY).toBeGreaterThan(0);

    const end = computePredictiveBack(400, 400, 400, 800);
    expect(end.raw).toBe(1);
    expect(end.belowOpacity).toBeCloseTo(1, 3);
    expect(end.topOpacity).toBe(0);
    expect(end.topBlur).toBeCloseTo(2, 3);
    expect(end.belowBlur).toBeCloseTo(0, 3);
    expect(end.belowRadius).toBeCloseTo(0, 3);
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
