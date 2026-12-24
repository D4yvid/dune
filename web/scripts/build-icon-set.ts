import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { innerSvg, renderIconModule } from './icon-set.ts';

const names: string[] = JSON.parse(readFileSync('src/lib/icons/names.json', 'utf8'));
const icons: Record<string, string> = {
  dune: innerSvg(readFileSync('src/lib/icons/dune-mono.svg', 'utf8')),
};

/** dune's own pixel icons, drawn on the same 24×24 grid as pixelarticons. */
for (const file of readdirSync('src/lib/icons/own').filter((f) => f.endsWith('.svg'))) {
  icons[file.replace(/\.svg$/, '')] = innerSvg(readFileSync(`src/lib/icons/own/${file}`, 'utf8'));
}

for (const name of names) {
  icons[name] = innerSvg(readFileSync(`node_modules/pixelarticons/svg/${name}.svg`, 'utf8'));
}

writeFileSync('src/lib/icons/paths.ts', renderIconModule(icons));
console.log(`wrote ${Object.keys(icons).length} icons to src/lib/icons/paths.ts`);
