/** The v9 identicon: an 8×8 mirrored pixel face drawn from a hash of the name. */
export const IDENTICON_PALETTE = [
  '#ea6962',
  '#d8a657',
  '#a9b665',
  '#7daea3',
  '#d3869b',
  '#e78a4e',
  '#89b482',
  '#ddc7a1',
] as const;

const SIZE = 8;

export function fnv1a(text: string): number {
  let x = 2166136261;
  for (const char of text) {
    x ^= char.charCodeAt(0);
    x = Math.imul(x, 16777619);
  }

  return x >>> 0;
}

export function identicon(name: string): { color: string; cells: boolean[][] } {
  let x = fnv1a(name);
  const color = IDENTICON_PALETTE[x % IDENTICON_PALETTE.length] ?? IDENTICON_PALETTE[0];
  const cells = Array.from({ length: SIZE }, () => Array<boolean>(SIZE).fill(false));

  for (let y = 1; y < SIZE - 1; y++) {
    const row = cells[y] ?? [];
    for (let col = 1; col < SIZE / 2; col++) {
      x = Math.imul(x ^ (x >>> 13), 1274126177) >>> 0;
      const on = x % 100 < 52;
      row[col] = on;
      row[SIZE - 1 - col] = on;
    }
  }

  return { color, cells };
}

/** Paints the identicon on an 8×8 canvas; the canvas background shows through. */
export function paintIdenticon(canvas: HTMLCanvasElement, name: string): void {
  const ctx = canvas.getContext('2d');

  if (!ctx) return;

  const { color, cells } = identicon(name);
  ctx.clearRect(0, 0, SIZE, SIZE);
  ctx.fillStyle = color;
  cells.forEach((row, y) => {
    row.forEach((on, x) => {
      if (on) ctx.fillRect(x, y, 1, 1);
    });
  });
}
