import { expect, test } from 'vitest';
import { iconPaths } from '../icons/paths';
import { SECTIONS, section } from './sections';

test('six sections in order, each with an icon in the set', () => {
  expect(SECTIONS.map((s) => s.title)).toEqual([
    'Account',
    'Agents',
    'Tools & languages',
    'Machines',
    'Appearance',
    'About',
  ]);

  for (const s of SECTIONS) expect(s.icon in iconPaths, s.icon).toBe(true);
});

test('section finds by id, or null', () => {
  expect(section('about')?.title).toBe('About');
  expect(section('nope')).toBeNull();
});
