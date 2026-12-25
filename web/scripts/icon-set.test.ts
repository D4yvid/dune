import { expect, test } from 'vitest';
import { innerSvg, renderIconModule } from './icon-set';

test('innerSvg keeps only the markup inside the svg element', () => {
  const svg = '<svg xmlns="x" viewBox="0 0 24 24">\n  <path d="M1 1h2v2H1z"/>\n</svg>\n';

  expect(innerSvg(svg)).toBe('<path d="M1 1h2v2H1z"/>');
});

test('innerSvg drops fill attributes so icons take the text color', () => {
  expect(innerSvg('<svg><rect x="1" y="2" width="1" height="1" fill="#ea6962"/></svg>')).toBe(
    '<rect x="1" y="2" width="1" height="1"/>',
  );
});

test('renderIconModule writes a typed, sorted map', () => {
  const out = renderIconModule({ zap: '<path d="b"/>', home: '<path d="a"/>' });

  expect(out).toContain(
    'export const iconPaths = {\n  home: \'<path d="a"/>\',\n  zap: \'<path d="b"/>\',\n} as const;',
  );

  expect(out).toContain('export type IconName = keyof typeof iconPaths;');
});
