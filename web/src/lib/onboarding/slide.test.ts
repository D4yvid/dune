import { expect, test } from 'vitest';
import { slide } from './slide';

test('going forward, the new step comes in from the right and the old one leaves to the left', () => {
  expect(slide(1, 'in')).toEqual({ axis: 'x', direction: 1, fade: true });
  expect(slide(1, 'out')).toEqual({ axis: 'x', direction: -1, fade: true });
});

test('going back, it mirrors: in from the left, out to the right', () => {
  expect(slide(-1, 'in')).toEqual({ axis: 'x', direction: -1, fade: true });
  expect(slide(-1, 'out')).toEqual({ axis: 'x', direction: 1, fade: true });
});
