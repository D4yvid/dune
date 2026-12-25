/** The PWA icons rendered from static/brand/dune.svg (a 24×24 pixel grid). */
export type IconPlanEntry = { file: string; size: number; glyph: number };

export function iconPlan(): IconPlanEntry[] {
  return [
    { file: 'icon-192.png', size: 192, glyph: 192 },
    { file: 'icon-512.png', size: 512, glyph: 480 },
    { file: 'apple-touch-icon.png', size: 180, glyph: 144 },
    { file: 'icon-maskable-512.png', size: 512, glyph: 384 },
  ];
}
