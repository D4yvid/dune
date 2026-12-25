import { expect, test, vi } from 'vitest';
import {
  frameCount,
  PIXEL_FPS,
  pixelAnimate,
  pixelKeyframes,
  poseCss,
  px,
  steppedEasing,
} from './pixel';

test('animations run at 30fps', () => {
  expect(PIXEL_FPS).toBe(30);
  expect(frameCount(300)).toBe(9);
  expect(frameCount(10)).toBe(1);
});

test('px snaps to a whole pixel and never yields -0', () => {
  expect(px(3.4)).toBe(3);
  expect(px(-2.6)).toBe(-3);
  expect(Object.is(px(-0.2), 0)).toBe(true);
});

test('a stepped easing holds each 1/30 s frame, then jumps', () => {
  const linear = (t: number) => t;
  const ease = steppedEasing(linear, 100); // 3 frames

  expect(ease(0)).toBe(0);
  expect(ease(0.2)).toBe(0);
  expect(ease(0.34)).toBeCloseTo(1 / 3, 9);
  expect(ease(0.99)).toBeCloseTo(2 / 3, 9);
  expect(ease(1)).toBe(1);
});

test('pose CSS moves in whole pixels only', () => {
  expect(poseCss({ x: 12.7, y: -0.4 })).toBe('transform: translate3d(13px, 0px, 0)');
  expect(poseCss({ x: 1, opacity: 0.5 })).toBe('transform: translate3d(1px, 0px, 0); opacity: 0.5');
  expect(poseCss({ scale: 0.9 })).toBe('transform: translate3d(0px, 0px, 0) scale(0.9)');
});

test('keyframes sample once per frame, snap, and never tween between frames', () => {
  const frames = pixelKeyframes((p) => ({ x: 10.4 * p }), 100);

  expect(frames.map((frame) => frame.transform)).toEqual([
    'translate3d(0px, 0px, 0)',
    'translate3d(3px, 0px, 0)',
    'translate3d(7px, 0px, 0)',
    'translate3d(10px, 0px, 0)',
  ]);

  for (const frame of frames) expect(frame.easing).toBe('step-end');
});

test('pixelAnimate plays the sampled frames over the whole duration', () => {
  const element = document.createElement('div');
  const animate = vi.fn();
  element.animate = animate;

  pixelAnimate(element, (p) => ({ y: 20 * p }), 200, { fill: 'forwards' });

  const [frames, options] = animate.mock.calls[0] ?? [];
  expect(frames).toHaveLength(7);
  expect(options).toEqual({ duration: 200, fill: 'forwards' });
});

test('pixelAnimate does nothing where the Web Animations API is missing', () => {
  const element = document.createElement('div');
  Object.defineProperty(element, 'animate', { value: undefined });

  expect(pixelAnimate(element, () => ({}), 100)).toBeNull();
});
