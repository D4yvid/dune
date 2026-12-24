import { readFileSync, writeFileSync } from 'node:fs';
import { Resvg } from '@resvg/resvg-js';
import { iconPlan } from './app-icons.ts';

const BACKGROUND = '#1b1b1b';
const source = readFileSync('static/brand/dune.svg', 'utf8');
const glyph = source.slice(
  source.indexOf('>', source.indexOf('<svg')) + 1,
  source.lastIndexOf('</svg>'),
);

for (const { file, size, glyph: glyphSize } of iconPlan()) {
  const scale = glyphSize / 24;
  const offset = (size - glyphSize) / 2;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" shape-rendering="crispEdges"><rect width="${size}" height="${size}" fill="${BACKGROUND}"/><g transform="translate(${offset} ${offset}) scale(${scale})">${glyph}</g></svg>`;
  const png = new Resvg(svg, { fitTo: { mode: 'original' } }).render().asPng();
  writeFileSync(`static/icons/${file}`, png);
  console.log(`wrote static/icons/${file}`);
}
