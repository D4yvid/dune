import { readFileSync } from 'node:fs';
import { describe, expect, test } from 'vitest';

const css = readFileSync('src/lib/styles/tokens.css', 'utf8');

const palette: [string, string][] = [
  ['--bg-rail', '#141414'],
  ['--bg-dim', '#1b1b1b'],
  ['--bg0', '#282828'],
  ['--bg1', '#32302f'],
  ['--bg3', '#45403d'],
  ['--bg-purple', '#443840'],
  ['--border-mention', '#5a4a54'],
  ['--fg', '#ddc7a1'],
  ['--fg-bright', '#fbf1c7'],
  ['--red', '#ea6962'],
  ['--orange', '#e78a4e'],
  ['--yellow', '#d8a657'],
  ['--green', '#a9b665'],
  ['--aqua', '#89b482'],
  ['--blue', '#7daea3'],
  ['--purple', '#d3869b'],
  ['--grey', '#928374'],
  ['--grey-dim', '#7c6f64'],
];

describe('tokens.css', () => {
  test.each(palette)('declares %s as %s', (name, hex) => {
    expect(css).toMatch(new RegExp(`${name}:\\s*${hex};`));
  });

  test('declares the three text sizes and the login display size', () => {
    expect(css).toContain('--text: 16.5px;');
    expect(css).toContain('--text-small: 14px;');
    expect(css).toContain('--text-tiny: 11px;');
    expect(css.match(/--text[a-z-]*:\s*[0-9.]+px/g)).toHaveLength(4);
    expect(css).toContain('--text-display: 33px;');
  });

  test('declares the v9 layout sizes', () => {
    for (const decl of [
      '--rail-w: 64px',
      '--side-w: 260px',
      '--right-w: 290px',
      '--accent-w: 2px',
    ]) {
      expect(css).toContain(decl);
    }
  });
});
