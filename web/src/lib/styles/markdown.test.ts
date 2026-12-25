import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';

const css = readFileSync('src/lib/styles/markdown.css', 'utf8');

test.each([
  ['h1', '# '],
  ['h2', '## '],
  ['h3', '### '],
])('markdown %s shows the %s prefix', (tag, prefix) => {
  expect(css).toMatch(new RegExp(`\\.markdown ${tag}::before \\{\\s*content: ["']${prefix}["'];`));
});

test('markdown headings use only the default size', () => {
  expect(css).toContain('font-size: var(--text);');
  expect(css).not.toMatch(/font-size:\s*[0-9]/);
});
