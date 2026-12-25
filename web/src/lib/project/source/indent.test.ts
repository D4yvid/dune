import { describe, expect, it } from 'vitest';
import { detectIndent } from './indent.ts';

describe('detectIndent', () => {
  it('finds two-space indents', () => {
    expect(detectIndent('a:\n  b:\n    c\n  d\n').size).toBe(2);
  });

  it('finds four-space indents', () => {
    expect(detectIndent('class A {\n    fun b() {\n        c()\n    }\n}\n').unit).toBe('    ');
  });

  it('finds tabs', () => {
    expect(detectIndent('int main() {\n\treturn 0;\n}\n').unit).toBe('\t');
  });

  it('falls back to four spaces on flat text', () => {
    expect(detectIndent('ABCD-1234\n0000-0000\n').size).toBe(4);
  });
});
