/** Turns a square RGBA image into a pixel-grid SVG that keeps the logo's shape and colors. */

type Rgb = [number, number, number];

const rgbAt = (rgba: Uint8Array, at: number): Rgb => [
  rgba[at] ?? 0,
  rgba[at + 1] ?? 0,
  rgba[at + 2] ?? 0,
];

const hex = (rgb: Rgb) => `#${rgb.map((c) => c.toString(16).padStart(2, '0')).join('')}`;
const opaque = (rgba: Uint8Array, at: number) => (rgba[at + 3] ?? 0) >= 128;

/** Bands of 32 levels per channel: each pixel takes its band's most common real color. */
function palette(rgba: Uint8Array): (rgb: Rgb) => string {
  const band = (rgb: Rgb) => rgb.map((c) => c >> 5).join(',');
  const counts = new Map<string, Map<string, number>>();

  for (let at = 0; at < rgba.length; at += 4) {
    if (!opaque(rgba, at)) continue;

    const rgb = rgbAt(rgba, at);
    const colors = counts.get(band(rgb)) ?? new Map<string, number>();
    colors.set(hex(rgb), (colors.get(hex(rgb)) ?? 0) + 1);
    counts.set(band(rgb), colors);
  }

  const winner = new Map([...counts].map(([key, colors]) => [key, mostCommon(colors)]));

  return (rgb) => winner.get(band(rgb)) ?? hex(rgb);
}

const mostCommon = (counts: Map<string, number>) =>
  [...counts].reduce((best, entry) => (entry[1] > best[1] ? entry : best))[0];

type Grid = { rgba: Uint8Array; size: number; block: number; snap: (rgb: Rgb) => string };

/** The block's most common opaque color, or null when less than three eighths of it is covered. */
function cellColor({ rgba, size, block, snap }: Grid, cx: number, cy: number): string | null {
  const counts = new Map<string, number>();
  let covered = 0;

  for (let y = cy * block; y < (cy + 1) * block; y++) {
    for (let x = cx * block; x < (cx + 1) * block; x++) {
      const at = (y * size + x) * 4;

      if (!opaque(rgba, at)) continue;

      covered++;
      const color = snap(rgbAt(rgba, at));
      counts.set(color, (counts.get(color) ?? 0) + 1);
    }
  }

  if (covered * 8 < block * block * 3) return null;

  return mostCommon(counts);
}

/** Each color's cells as one path, with neighbouring cells in a row merged into a run. */
function paths(cells: (string | null)[][]): Map<string, string> {
  const out = new Map<string, string>();

  cells.forEach((row, y) => {
    let x = 0;

    while (x < row.length) {
      const color = row[x];
      let end = x + 1;

      while (end < row.length && row[end] === color) end++;

      if (color) out.set(color, `${out.get(color) ?? ''}M${x} ${y}h${end - x}v1h-${end - x}z`);

      x = end;
    }
  });

  return out;
}

/**
 * `rgba` is `size`×`size` straight (not premultiplied) RGBA; the result is a `grid`×`grid` SVG.
 */
export function pixelate(rgba: Uint8Array, size: number, grid: number): string {
  const source: Grid = { rgba, size, block: size / grid, snap: palette(rgba) };
  const cells = Array.from({ length: grid }, (_, cy) =>
    Array.from({ length: grid }, (_, cx) => cellColor(source, cx, cy)),
  );

  const body = [...paths(cells)].map(([color, d]) => `<path fill="${color}" d="${d}"/>`).join('');

  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${grid} ${grid}" shape-rendering="crispEdges">${body}</svg>`;
}
