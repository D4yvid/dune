import { expect, test } from 'vitest';
import { pixelate } from './pixelate';

const RED = [255, 0, 0, 255];
const BLUE = [0, 0, 255, 255];
const NONE = [0, 0, 0, 0];

/** Builds an RGBA buffer from rows of pixels. */
const image = (rows: number[][][]) => Uint8Array.from(rows.flat(2));

test('a cell is filled when at least half its block is covered, with the most common color', () => {
  const rgba = image([
    [RED, RED, NONE, NONE],
    [RED, BLUE, RED, NONE],
    [NONE, NONE, BLUE, BLUE],
    [NONE, NONE, BLUE, RED],
  ]);

  expect(pixelate(rgba, 4, 2)).toBe(
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 2 2" shape-rendering="crispEdges">' +
      '<path fill="#ff0000" d="M0 0h1v1h-1z"/>' +
      '<path fill="#0000ff" d="M1 1h1v1h-1z"/>' +
      '</svg>',
  );
});

test('neighbouring cells of one color merge into one run per row', () => {
  const rgba = image([
    [RED, RED, RED, RED],
    [NONE, NONE, NONE, RED],
    [NONE, NONE, NONE, NONE],
    [NONE, NONE, NONE, NONE],
  ]);

  expect(pixelate(rgba, 4, 4)).toContain('<path fill="#ff0000" d="M0 0h4v1h-4zM3 1h1v1h-1z"/>');
});

test('an empty image gives an empty grid', () => {
  expect(pixelate(new Uint8Array(4 * 4 * 4), 4, 2)).toBe(
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 2 2" shape-rendering="crispEdges"></svg>',
  );
});

test('a block covered three eighths or more is filled, so thin strokes survive', () => {
  const rgba = image([
    [RED, NONE, NONE, NONE],
    [RED, NONE, NONE, NONE],
    [RED, NONE, NONE, NONE],
    [RED, NONE, NONE, NONE],
  ]);

  expect(pixelate(rgba, 4, 1)).toBe(
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1" shape-rendering="crispEdges"></svg>',
  );

  expect(
    pixelate(
      image([
        [RED, RED],
        [RED, NONE],
      ]),
      2,
      1,
    ),
  ).toContain('fill="#ff0000"');

  expect(
    pixelate(
      image([
        [RED, NONE, NONE, NONE],
        [RED, NONE, NONE, NONE],
        [RED, RED, NONE, NONE],
        [RED, RED, NONE, NONE],
      ]),
      4,
      1,
    ),
  ).toContain('fill="#ff0000"');
});

test('near colors share a band and take its most common color, so gradients become flat steps', () => {
  const NEAR = [250, 10, 5, 255];
  const rgba = image([
    [RED, RED, RED, RED],
    [RED, RED, RED, RED],
    [NEAR, NEAR, BLUE, BLUE],
    [NEAR, RED, BLUE, BLUE],
  ]);

  expect(pixelate(rgba, 4, 2)).toBe(
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 2 2" shape-rendering="crispEdges">' +
      '<path fill="#ff0000" d="M0 0h2v1h-2zM0 1h1v1h-1z"/>' +
      '<path fill="#0000ff" d="M1 1h1v1h-1z"/>' +
      '</svg>',
  );
});

test('distinct hues stay apart, so a rainbow keeps its colors', () => {
  const GREEN = [0, 200, 0, 255];
  const rgba = image([
    [RED, BLUE],
    [GREEN, NONE],
  ]);

  const svg = pixelate(rgba, 2, 2);

  for (const color of ['#ff0000', '#0000ff', '#00c800']) expect(svg).toContain(`fill="${color}"`);
});
