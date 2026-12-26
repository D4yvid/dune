import { expect, test } from 'vitest';
import { localNixPackages } from './nix-packages.ts';

const packages = localNixPackages();

test('languages come as bundles of attributes, with their logos', () => {
  const [rust] = packages.search({ text: 'rust', kind: 'language' });

  expect(rust?.attrs).toContain('cargo');
  expect(rust?.logo).toBe('/brands/languages/rust.svg');
});

test('libraries filter by package set', () => {
  const python = packages.search({ text: '', kind: 'library', set: 'python3Packages' });

  expect(python.length).toBeGreaterThan(0);
  expect(python.every((p) => p.id.startsWith('python3Packages.'))).toBe(true);
});

test('Packages lists every attribute once, those of bundles included', () => {
  const all = packages.search({ text: '', kind: 'package' });
  const ids = all.map((p) => p.id);

  expect(ids).toContain('cargo');
  expect(ids).toContain('python3Packages.requests');
  expect(new Set(ids).size).toBe(ids.length);
});
