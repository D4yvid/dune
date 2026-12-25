import { expect, test } from 'vitest';
import { contrastOnBg, onDark } from './brand-logos';

test('inherited and near-black fills become the light foreground', () => {
  expect(onDark('<svg fill="currentColor" width="1em" height="1em"><path/></svg>')).toBe(
    '<svg fill="#ddc7a1"><path/></svg>',
  );

  expect(onDark('<svg><g fill="#181616"><path/></g></svg>')).toBe(
    '<svg fill="#ddc7a1"><g fill="#ddc7a1"><path/></g></svg>',
  );
});

test('matches dark fills whatever their case', () => {
  expect(onDark('<svg fill="#fff"><path fill="#231F20"/></svg>')).toBe(
    '<svg fill="#fff"><path fill="#ddc7a1"/></svg>',
  );
});

test('brand colors stay as they are', () => {
  expect(onDark('<svg fill="#fff"><path fill="#D97757"/></svg>')).toBe(
    '<svg fill="#fff"><path fill="#D97757"/></svg>',
  );
});

test('an SVG without any fill gets the foreground instead of black', () => {
  expect(onDark('<svg viewBox="0 0 1 1"><path/></svg>')).toBe(
    '<svg fill="#ddc7a1" viewBox="0 0 1 1"><path/></svg>',
  );
});

test('single quotes, spaces after the colon and dark strokes are caught too', () => {
  expect(onDark("<svg fill='#fff'><path fill='#000'/></svg>")).toBe(
    "<svg fill='#fff'><path fill='#ddc7a1'/></svg>",
  );

  expect(onDark('<svg fill="#fff"><path style="fill: #000"/></svg>')).toBe(
    '<svg fill="#fff"><path style="fill: #ddc7a1"/></svg>',
  );

  expect(onDark('<svg fill="#fff"><path stroke="#000"/></svg>')).toBe(
    '<svg fill="#fff"><path stroke="#ddc7a1"/></svg>',
  );
});

test('unfilled paths in a partly filled SVG get the foreground through the root', () => {
  expect(onDark('<svg viewBox="0 0 1 1"><path fill="#D97757"/><path/></svg>')).toBe(
    '<svg fill="#ddc7a1" viewBox="0 0 1 1"><path fill="#D97757"/><path/></svg>',
  );
});

test('a root tag followed by a newline is handled', () => {
  expect(onDark('<svg\n  viewBox="0 0 1 1"><path/></svg>')).toBe(
    '<svg fill="#ddc7a1"\n  viewBox="0 0 1 1"><path/></svg>',
  );
});

test('dark brand colors are lifted toward white until readable, keeping their hue', () => {
  const out = onDark('<svg fill="#fff"><path fill="#4040b2"/><path fill="#3A4D54"/></svg>');
  const [terraform, docker] = [...out.matchAll(/fill="(#[0-9a-f]{3,6})"/gi)]
    .slice(1)
    .map((m) => m[1]);

  expect(terraform).not.toBe('#4040b2');
  expect(contrastOnBg(terraform ?? '')).toBeGreaterThanOrEqual(3);
  expect(contrastOnBg(docker ?? '')).toBeGreaterThanOrEqual(3);
  // Still blue-ish: blue stays the strongest channel.
  const [r, g, b] = [1, 3, 5].map((i) => Number.parseInt((terraform ?? '').slice(i, i + 2), 16));
  expect(b).toBeGreaterThan(r ?? 0);
  expect(b).toBeGreaterThan(g ?? 0);
});
