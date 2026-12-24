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

test('focus rings are pixel frames with chamfered corners, not browser outlines', () => {
  const base = readFileSync('src/lib/styles/base.css', 'utf8');
  const focus = base.match(/:focus-visible \{[^}]*\}/)?.[0] ?? '';
  const ring = base.match(/:root \{\s*--ring-size[^}]*\}/)?.[0] ?? '';

  expect(focus).toMatch(/outline: none/);
  expect(focus).toMatch(/background-size: var\(--ring-size\)/);
  // Four 2px bars that stop 2px short of each corner.
  expect(ring).toMatch(
    /--ring-size:\s*calc\(100% - 4px\) 2px,\s*calc\(100% - 4px\) 2px,\s*2px calc\(100% - 4px\),\s*2px calc\(100% - 4px\)/,
  );

  expect(ring).toMatch(/--ring-position:\s*2px 0,\s*2px 100%,\s*0 2px,\s*100% 2px/);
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
  const base = readFileSync('src/lib/styles/base.css', 'utf8');

  expect(input).toMatch(/\.input:focus-visible \{[^}]*border-color: transparent/);
  expect(input).toMatch(/\.input\[aria-invalid='true'\] \{[^}]*--ring-color: var\(--red\)/);
  expect(base).toMatch(/var\(--ring-color, var\(--purple\)\)/);
});
