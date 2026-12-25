import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from 'vitest';

/** Heading sizes live only in markdown.css; everything else uses the three text sizes. */
const ALLOWED_SIZES = new Set([
  'var(--size)',
  'var(--text)',
  'var(--text-small)',
  'var(--text-tiny)',
  'inherit',
]);

/** The one exception: the name on the login screen. */
const DISPLAY_OK = /components\/LoginForm\.svelte$/;

function files(dir: string): string[] {
  return readdirSync(dir).flatMap((entry) => {
    const path = join(dir, entry);

    return statSync(path).isDirectory() ? files(path) : [path];
  });
}

const sources = [...files('src/lib'), ...files('src/routes')].filter(
  (path) => /\.(svelte|css)$/.test(path) && !path.endsWith('markdown.css'),
);

test.each(sources)('%s uses only the three text sizes', (path) => {
  const css = readFileSync(path, 'utf8').replace(/@font-face\s*\{[^}]*\}/g, '');
  const sizes = [...css.matchAll(/font-size:\s*([^;]+);/g)].map((m) => m[1]?.trim());

  for (const size of sizes) {
    const allowed =
      ALLOWED_SIZES.has(size ?? '') || (size === 'var(--text-display)' && DISPLAY_OK.test(path));

    expect(allowed, `${path}: font-size ${size}`).toBe(true);
  }
});

test('base.css resets headings to the surrounding text', () => {
  const base = readFileSync('src/lib/styles/base.css', 'utf8');

  expect(base).toMatch(
    /:where\(h1, h2, h3, h4, h5, h6\) \{\s*font-size: inherit;\s*font-weight: inherit;/,
  );
});

test('the focus ring is a square outline that shows only after Tab', () => {
  const base = readFileSync('src/lib/styles/base.css', 'utf8');

  expect(base).toMatch(/:focus-visible \{\s*outline: none;\s*\}/);
  expect(base).toMatch(
    /html\[data-focus-ring\] :focus-visible \{\s*outline: 2px solid var\(--ring-color, var\(--purple\)\);\s*outline-offset: -2px;/,
  );

  expect(base).not.toMatch(/--ring-size|ring-on-top/);
});

test('no component draws a plain outline ring of its own', () => {
  const ring = /outline:\s*2px solid var\(--purple\)/;

  for (const path of sources) expect(readFileSync(path, 'utf8'), path).not.toMatch(ring);
});

test('the login name uses the display size', () => {
  const login = readFileSync('src/lib/components/LoginForm.svelte', 'utf8');
  const tokens = readFileSync('src/lib/styles/tokens.css', 'utf8');

  expect(login).toMatch(/\.name \{[^}]*font-size: var\(--text-display\)/);
  expect(tokens).toMatch(/--text-display: 33px;/);
});

test('a focused field shows one frame: its own border steps aside, and an invalid field keeps red', () => {
  const input = readFileSync('src/lib/components/TextInput.svelte', 'utf8');

  expect(input).toMatch(
    /:global\(html\[data-focus-ring\]\) \.control:has\(\.input:focus-visible\) \{[^}]*border-color: transparent/,
  );

  expect(input).toMatch(/\.control\[data-invalid='true'\] \{[^}]*--ring-color: var\(--red\)/);
});
