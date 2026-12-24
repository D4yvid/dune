import { expect, test } from 'vitest';
import { iconPlan } from './app-icons';

test('iconPlan lists the PWA icons with integer pixel scales', () => {
  expect(iconPlan()).toEqual([
    { file: 'icon-192.png', size: 192, glyph: 192 },
    { file: 'icon-512.png', size: 512, glyph: 480 },
    { file: 'apple-touch-icon.png', size: 180, glyph: 144 },
    { file: 'icon-maskable-512.png', size: 512, glyph: 384 },
  ]);
});

test('every glyph is an integer multiple of the 24px grid and fits its canvas', () => {
  for (const entry of iconPlan()) {
    expect(entry.glyph % 24).toBe(0);
    expect(entry.glyph).toBeLessThanOrEqual(entry.size);
  }
});
