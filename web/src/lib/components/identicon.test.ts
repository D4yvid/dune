import { expect, test } from 'vitest';
import { fnv1a, IDENTICON_PALETTE, identicon } from './identicon';

const rows = (cells: boolean[][]) => cells.map((row) => row.map((on) => (on ? 1 : 0)).join(''));

test('fnv1a matches the v9 hash', () => {
  expect(fnv1a('Pearl')).toBe(1962573107);
});

test('identicon matches the v9 art for Pearl', () => {
  const art = identicon('Pearl');

  expect(art.color).toBe('#7daea3');
  expect(rows(art.cells)).toEqual([
    '00000000',
    '01111110',
    '00011000',
    '00111100',
    '00100100',
    '00000000',
    '01011010',
    '00000000',
  ]);
});

test('identicon is mirrored, framed and colored from the palette', () => {
  for (const name of ['Pearl', 'Tony', 'Mark', 'Leo', 'club-device']) {
    const { color, cells } = identicon(name);

    expect(IDENTICON_PALETTE).toContain(color);
    for (let y = 0; y < 8; y++) {
      expect(cells[y]?.[0]).toBe(false);
      for (let x = 0; x < 8; x++) {
        expect(cells[y]?.[x]).toBe(cells[y]?.[7 - x]);
      }
    }

    expect(cells[0]?.some(Boolean)).toBe(false);
    expect(cells[7]?.some(Boolean)).toBe(false);
  }
});

test('different names draw different art', () => {
  expect(rows(identicon('Tony').cells)).not.toEqual(rows(identicon('Pearl').cells));
  expect(identicon('Tony').color).toBe('#e78a4e');
});
