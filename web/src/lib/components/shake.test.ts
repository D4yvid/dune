import { afterEach, expect, test, vi } from 'vitest';
import { SHAKE_FPS, shake, shakeFrames } from './shake';

afterEach(() => vi.unstubAllGlobals());

test('the shake moves in whole pixels, side to side, and ends at rest', () => {
  const offsets = shakeFrames().map((frame) => frame.transform);

  expect(offsets[0]).toBe('translateX(0px)');
  expect(offsets.at(-1)).toBe('translateX(0px)');
  for (const offset of offsets) expect(offset).toMatch(/^translateX\(-?\d+px\)$/);
  const px = offsets.map((offset) => Number(String(offset).match(/-?\d+/)?.[0]));
  expect(Math.max(...px.map(Math.abs))).toBe(8);
  expect(px.some((value) => value < 0) && px.some((value) => value > 0)).toBe(true);
});

test('plays at 30fps: every frame holds for 1/30 s and jumps, never tweens', () => {
  const element = document.createElement('input');
  const animate = vi.fn();
  element.animate = animate;

  shake(element);

  const [frames, options] = animate.mock.calls[0] ?? [];
  expect(SHAKE_FPS).toBe(30);
  expect(frames.length).toBeGreaterThan(10);
  expect(options.duration).toBeCloseTo(((frames.length - 1) * 1000) / 30, 6);
  for (const frame of frames) expect(frame.easing).toBe('step-end');
});

test('stays still when the user prefers reduced motion', () => {
  vi.stubGlobal('matchMedia', () => ({ matches: true }));
  const element = document.createElement('input');
  const animate = vi.fn();
  element.animate = animate;

  shake(element);

  expect(animate).not.toHaveBeenCalled();
});
