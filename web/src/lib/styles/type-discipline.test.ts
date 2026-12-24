import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from 'vitest';

/** Heading styles (bold, other sizes) live only in markdown.css. */
const ALLOWED_SIZES = new Set([
  'var(--size)',
  'var(--text)',
  'var(--text-small)',
  'var(--text-tiny)',
  'inherit',
]);

function files(dir: string): string[] {
  return readdirSync(dir).flatMap((entry) => {
    const path = join(dir, entry);

    return statSync(path).isDirectory() ? files(path) : [path];
  });
}

const sources = [...files('src/lib'), ...files('src/routes')].filter(
  (path) => /\.(svelte|css)$/.test(path) && !path.endsWith('markdown.css'),
);

test.each(sources)('%s uses only the three text sizes, in regular weight', (path) => {
  const css = readFileSync(path, 'utf8').replace(/@font-face\s*\{[^}]*\}/g, '');
  const sizes = [...css.matchAll(/font-size:\s*([^;]+);/g)].map((m) => m[1]?.trim());
  const bold = css.match(/font-weight:\s*(bold|[6-9]00)/);

  for (const size of sizes) {
    expect(ALLOWED_SIZES, `${path}: font-size ${size}`).toContain(size);
  }

  expect(bold, `${path}: bold outside markdown`).toBeNull();
});

test('base.css resets headings to the surrounding text', () => {
  const base = readFileSync('src/lib/styles/base.css', 'utf8');

  expect(base).toMatch(
    /:where\(h1, h2, h3, h4, h5, h6\) \{\s*font-size: inherit;\s*font-weight: inherit;/,
  );
});
