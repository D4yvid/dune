/**
 * Neutral darks that vanish on dune's dark surfaces; they become the v9
 * foreground. Matched case-insensitively. Helm's navy goes light too.
 */
const DARK_FILLS = [
  'currentColor',
  '#000',
  '#000000',
  '#181616',
  '#231f20',
  '#252f3e',
  '#1a1918',
  '#0f1689',
];

/** Same value as `--fg` in src/lib/styles/tokens.css: change both together. */
const LIGHT = '#ddc7a1';
/** Same value as `--bg0` in tokens.css, the surface logos sit on. */
const SURFACE = '#282828';
/** WCAG contrast a logo color needs against the surface (graphics: 3:1). */
const MIN_CONTRAST = 3;

const PAINT = /(fill|stroke)(\s*=\s*["']|\s*:\s*)(#[0-9a-f]{3,6}\b|currentColor)/gi;

const channels = (hex: string): number[] => {
  const raw = hex.slice(1);
  const full = raw.length === 3 ? [...raw].map((c) => c + c).join('') : raw;

  return [0, 2, 4].map((i) => Number.parseInt(full.slice(i, i + 2), 16));
};

const luminance = (rgb: number[]) => {
  const [r = 0, g = 0, b = 0] = rgb.map((v) => {
    const c = v / 255;

    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });

  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

const contrast = (a: number[], b: number[]) => {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);

  return ((hi ?? 0) + 0.05) / ((lo ?? 0) + 0.05);
};

/** Contrast of a hex color against the surface logos sit on. */
export const contrastOnBg = (hex: string) => contrast(channels(hex), channels(SURFACE));

const toHex = (rgb: number[]) =>
  `#${rgb.map((v) => Math.round(v).toString(16).padStart(2, '0')).join('')}`;

/** Mixes a color toward white, in small steps, until it reads on the surface; the hue is kept. */
function lift(hex: string): string {
  const rgb = channels(hex);
  const surface = channels(SURFACE);

  for (let t = 0; t <= 1; t += 0.05) {
    const mixed = rgb.map((v) => v + (255 - v) * t);

    if (contrast(mixed, surface) >= MIN_CONTRAST) return t === 0 ? hex : toHex(mixed);
  }

  return LIGHT;
}

const isDarkNeutral = (value: string) =>
  DARK_FILLS.some((dark) => dark.toLowerCase() === value.toLowerCase());

/**
 * Makes a brand SVG readable on dark: neutral darks and inherited paint
 * become the foreground, other dark colors are lifted until readable, and an
 * SVG with no fill on its root gets the foreground (unfilled shapes paint black).
 */
export function onDark(svg: string): string {
  let out = svg.replace(PAINT, (_match, prop: string, sep: string, value: string) => {
    if (isDarkNeutral(value)) return `${prop}${sep}${LIGHT}`;

    return value.startsWith('#') ? `${prop}${sep}${lift(value)}` : `${prop}${sep}${value}`;
  });

  const root = /<svg\b[^>]*>/.exec(out)?.[0] ?? '';

  if (root && !/\sfill\s*=/.test(root)) out = out.replace(/<svg\b/, `<svg fill="${LIGHT}"`);

  return out.replace(/ (width|height)="1em"/g, '');
}
