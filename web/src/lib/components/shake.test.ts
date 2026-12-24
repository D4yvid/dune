import { afterEach, expect, test, vi } from 'vitest';
import { SHAKE_FPS, shake, shakeFrames } from './shake';

afterEach(() => vi.unstubAllGlobals());

test('the shake moves in whole pixels, side to side, and ends at rest', () => {
  const offsets = shakeFrames().map((frame) => frame.transform);

  expect(offsets[0]).toBe('translateX(0px)');
  expect(offsets.at(-1)).toBe('translateX(0px)');
  for (const offset of offsets) expect(offset).toMatch(/^translateX\(-?\d+px\)$/);
  expect(offsets).toContain('translateX(-8px)');
  expect(offsets).toContain('translateX(8px)');
});

test('plays at 15fps: every frame holds for 1/15 s with no easing between', () => {
  const element = document.createElement('input');
  const animate = vi.fn();
  element.animate = animate;

  shake(element);

  const [frames, options] = animate.mock.calls[0] ?? [];
  expect(SHAKE_FPS).toBe(15);
  expect(options.duration).toBeCloseTo(((frames.length - 1) * 1000) / 15, 6);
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
