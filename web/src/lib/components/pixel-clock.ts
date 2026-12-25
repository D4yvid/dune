/**
 * A 32×32 pixel analog clock: a round face with a rim, twelve ticks and three
 * hands drawn with Bresenham lines, so every pixel is whole (no anti-aliasing).
 */
export type ClockPart = 'face' | 'rim' | 'tick' | 'major' | 'hour' | 'minute' | 'second' | 'hub';
export type ClockPixel = { x: number; y: number; part: ClockPart };

export const CLOCK_GRID = 32;
const C = 15.5;

function line(x0: number, y0: number, x1: number, y1: number): [number, number][] {
  const points: [number, number][] = [];
  const dx = Math.abs(x1 - x0);
  const dy = -Math.abs(y1 - y0);
  const sx = x0 < x1 ? 1 : -1;
  const sy = y0 < y1 ? 1 : -1;
  let err = dx + dy;
  let x = x0;
  let y = y0;

  for (;;) {
    points.push([x, y]);

    if (x === x1 && y === y1) break;

    const e2 = 2 * err;

    if (e2 >= dy) {
      err += dy;
      x += sx;
    }

    if (e2 <= dx) {
      err += dx;
      y += sy;
    }
  }

  return points;
}

/** The point `r` pixels from the middle at `deg` degrees clockwise from twelve, rounded. */
const polar = (deg: number, r: number): [number, number] => {
  const rad = ((deg - 90) * Math.PI) / 180;

  return [Math.round(C + Math.cos(rad) * r), Math.round(C + Math.sin(rad) * r)];
};

type Set = (x: number, y: number, part: ClockPart) => void;

function face(set: Set) {
  for (let y = 0; y < CLOCK_GRID; y++) {
    for (let x = 0; x < CLOCK_GRID; x++) {
      const d = Math.hypot(x - C, y - C);

      if (d <= 14.2) set(x, y, 'face');

      if (d >= 13.6 && d <= 15.1) set(x, y, 'rim');
    }
  }
}

function ticks(set: Set) {
  for (let h = 0; h < 12; h++) {
    const major = h % 3 === 0;
    const [x0, y0] = polar(h * 30, major ? 11.2 : 12.2);
    const [x1, y1] = polar(h * 30, 13);

    for (const [x, y] of line(x0, y0, x1, y1)) set(x, y, major ? 'major' : 'tick');
  }
}

export function clockPixels(hours: number, minutes: number, seconds?: number): ClockPixel[] {
  const grid = new Map<string, ClockPixel>();
  const set = (x: number, y: number, part: ClockPart) => grid.set(`${x},${y}`, { x, y, part });
  const hand = (deg: number, length: number, part: ClockPart, tail = 0, thick = false) => {
    const [x0, y0] = polar(deg + 180, tail);
    const [x1, y1] = polar(deg, length);

    for (const [x, y] of line(x0, y0, x1, y1)) {
      set(x, y, part);

      if (thick && Math.hypot(x - C, y - C) < length * 0.7) set(x + 1, y, part);
    }
  };

  const minute = minutes + (seconds ?? 0) / 60;

  face(set);
  ticks(set);
  hand(((hours % 12) + minute / 60) * 30, 7.5, 'hour', 0, true);
  hand(minute * 6, 11.2, 'minute');

  if (seconds !== undefined) hand(seconds * 6, 11.8, 'second', 2.5);

  for (const [x, y] of [
    [15, 15],
    [16, 15],
    [15, 16],
    [16, 16],
  ] as const)
    set(x, y, 'hub');

  return [...grid.values()];
}
