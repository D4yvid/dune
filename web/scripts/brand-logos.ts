/** Dark fills that vanish on dune's dark surfaces; recolored to the v9 foreground. */
/** Matched case-insensitively. Helm's navy is unreadable on dark, so it goes light too. */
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

const LIGHT = '#ddc7a1';

/** Makes a brand SVG readable on dark: dark or inherited fills become the foreground color. */
export function onDark(svg: string): string {
  let out = svg;

  for (const dark of DARK_FILLS) {
    out = out.replace(
      new RegExp(`fill(="|:)${dark}\\b`, 'gi'),
      (_match, sep) => `fill${sep}${LIGHT}`,
    );
  }

  // An SVG with no fill at all paints black.
  if (!/fill[=:]/.test(out)) out = out.replace('<svg ', `<svg fill="${LIGHT}" `);

  return out.replace(/ (width|height)="1em"/g, '');
}
