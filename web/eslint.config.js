import stylistic from '@stylistic/eslint-plugin';
import svelteParser from 'svelte-eslint-parser';
import tseslint from 'typescript-eslint';

const padding = [
  'error',
  { blankLine: 'always', prev: '*', next: 'return' },
  { blankLine: 'always', prev: '*', next: 'if' },
  { blankLine: 'always', prev: 'if', next: '*' },
  {
    blankLine: 'always',
    prev: ['multiline-const', 'multiline-let', 'multiline-expression'],
    next: '*',
  },
];

const bannedCasts = [
  'error',
  {
    selector: 'TSAsExpression > TSAnyKeyword.typeAnnotation',
    message: 'Do not use `as any`.',
  },
  {
    selector: 'TSAsExpression > TSNeverKeyword.typeAnnotation',
    message: 'Do not use `as never`.',
  },
  {
    selector: 'TSAsExpression > TSAsExpression > TSUnknownKeyword.typeAnnotation',
    message: 'Do not use `as unknown as`.',
  },
];

const rules = {
  '@stylistic/padding-line-between-statements': padding,
  'no-restricted-syntax': bannedCasts,
};

export default [
  {
    ignores: ['node_modules/**', '.svelte-kit/**', 'build/**', 'src/lib/proto/**', '**/*.d.ts'],
  },
  {
    files: ['**/*.ts', '**/*.js'],
    languageOptions: { parser: tseslint.parser, ecmaVersion: 'latest', sourceType: 'module' },
    plugins: { '@stylistic': stylistic },
    rules,
  },
  {
    files: ['**/*.svelte'],
    languageOptions: {
      parser: svelteParser,
      parserOptions: { parser: tseslint.parser, extraFileExtensions: ['.svelte'] },
    },
    plugins: { '@stylistic': stylistic },
    rules,
  },
];
