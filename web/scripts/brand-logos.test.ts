import { expect, test } from 'vitest';
import { onDark } from './brand-logos';

test('inherited and near-black fills become the light foreground', () => {
  expect(onDark('<svg fill="currentColor" width="1em" height="1em"><path/></svg>')).toBe(
    '<svg fill="#ddc7a1"><path/></svg>',
  );

  expect(onDark('<svg><g fill="#181616"><path/></g></svg>')).toBe(
    '<svg><g fill="#ddc7a1"><path/></g></svg>',
  );
});

test('matches dark fills whatever their case', () => {
  expect(onDark('<svg><path fill="#231F20"/></svg>')).toBe('<svg><path fill="#ddc7a1"/></svg>');
});

test('brand colors stay as they are', () => {
  expect(onDark('<svg><path fill="#D97757"/></svg>')).toBe('<svg><path fill="#D97757"/></svg>');
});

test('an SVG without any fill gets the foreground instead of black', () => {
  expect(onDark('<svg viewBox="0 0 1 1"><path/></svg>')).toBe(
    '<svg fill="#ddc7a1" viewBox="0 0 1 1"><path/></svg>',
  );
});
