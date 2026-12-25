import { expect, test } from 'vitest';
import { formatDirective, parseDirectives } from './directives.ts';

test('directives parse out of text with their arguments, and format back the same', () => {
  const raw = '{!@code-reference(symbol: "Foo::print_struct", file_name: "foo.rs")!}';

  expect(parseDirectives(`see ${raw} now`)).toEqual([
    { text: 'see ' },
    {
      directive: {
        name: 'code-reference',
        args: { symbol: 'Foo::print_struct', file_name: 'foo.rs' },
      },
      raw,
    },
    { text: ' now' },
  ]);

  expect(
    formatDirective('code-reference', { symbol: 'Foo::print_struct', file_name: 'foo.rs' }),
  ).toBe(raw);

  expect(parseDirectives('{!@adr(number: 12)!}')).toEqual([
    { directive: { name: 'adr', args: { number: 12 } }, raw: '{!@adr(number: 12)!}' },
  ]);
});

test('quotes and backslashes escape; an escaped or malformed directive stays text', () => {
  const raw = formatDirective('doc', { path: 'a "b" \\c' });

  expect(raw).toBe('{!@doc(path: "a \\"b\\" \\\\c")!}');
  expect(parseDirectives(raw)).toEqual([
    { directive: { name: 'doc', args: { path: 'a "b" \\c' } }, raw },
  ]);

  expect(parseDirectives('\\{!@adr(number: 1)!}')).toEqual([{ text: '{!@adr(number: 1)!}' }]);
  expect(parseDirectives('{!@adr(number 1)!} {!@Bad(x: 1)!}')).toEqual([
    { text: '{!@adr(number 1)!} {!@Bad(x: 1)!}' },
  ]);
});
