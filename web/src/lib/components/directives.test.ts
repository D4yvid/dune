import { expect, test } from 'vitest';
import fixtures from '../../../../crates/dune-core/tests/fixtures/directives.json';
import {
  type DirectiveValue,
  formatDirective,
  parseDirectives,
  plainDirectives,
} from './directives.ts';

// The fixtures are shared with the Rust parser in dune-core, so the two never disagree (DESIGN §11.9).

test.each(fixtures.parse)('parses $input', ({ input, segments }) => {
  expect(parseDirectives(input)).toEqual(segments);
});

/** JSON's union of shapes gives absent keys as undefined; a directive's arguments have none. */
const argsOf = (args: Record<string, DirectiveValue | undefined>) =>
  Object.fromEntries(
    Object.entries(args).filter(
      (entry): entry is [string, DirectiveValue] => entry[1] !== undefined,
    ),
  );

test.each(fixtures.format)('formats $name', ({ name, args: raw, output }) => {
  const args = argsOf(raw);

  expect(formatDirective(name, args)).toBe(output);
  expect(parseDirectives(output)).toEqual([{ directive: { name, args }, raw: output }]);
});

test('a plain one-line view shows each directive as its first argument', () => {
  expect(
    plainDirectives(
      'saves through {!@code-reference(symbol: "TokenStore.save", kind: "method")!}.',
    ),
  ).toBe('saves through TokenStore.save.');
});
