import { expect, test } from 'vitest';
import { snapIconSize, TEXT_PX } from './pixel-grid.svelte';

test.each([
  // target css px, device pixel ratio, snapped css px
  [16.5, 2, 12],
  [24, 2, 24],
  [16.5, 3, 16],
  [16, 1.5, 16],
  [16.5, 1, 24],
  [11, 3, 8],
  [48, 1.5, 48],
])('snapIconSize(%d, %d) is %d', (target, dpr, expected) => {
  expect(snapIconSize(target, dpr)).toBe(expected);
});

test('every snapped size puts a whole number of device pixels in each icon pixel', () => {
  for (const dpr of [1, 1.25, 1.5, 2, 2.625, 3]) {
    for (const target of [11, 14, 16.5, 24, 48]) {
      const devicePerCell = (snapIconSize(target, dpr) * dpr) / 24;

      expect(devicePerCell).toBeCloseTo(Math.round(devicePerCell), 9);
      expect(devicePerCell).toBeGreaterThanOrEqual(1);
    }
  }
});

test('text sizes map to their pixel values', () => {
  expect(TEXT_PX).toEqual({ default: 16.5, small: 14, tiny: 11 });
});

test('snaps to other grids, like the 8×8 identicon', () => {
  expect(snapIconSize(14, 2, 8)).toBe(16);
  expect(snapIconSize(44, 2, 8)).toBe(44);
  expect(snapIconSize(28, 1, 8)).toBe(32);
});

test.each([
  [44, 1, 40],
  [44, 1.25, 38.4],
  [44, 2, 44],
  [44, 3, 128 / 3],
])(
  'fit mode never exceeds the target: snapIconSize(%d, %d, 8, fit) is %d',
  (target, dpr, expected) => {
    expect(snapIconSize(target, dpr, 8, 'fit')).toBeCloseTo(expected, 9);
  },
);
