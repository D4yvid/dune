import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';

test('the fill width has a plain fallback before round(), for browsers without it', () => {
  const css = readFileSync('src/lib/components/ProgressBar.svelte', 'utf8');

  expect(css).toMatch(/width: calc\(var\(--pct\) \* 1%\);\s*width: round\(/);
});
