import { createRawSnippet } from 'svelte';

/** A children snippet holding plain text, for component tests. */
export const text = (value: string) =>
  createRawSnippet(() => ({ render: () => `<span>${value}</span>` }));

/** The value, or a thrown error naming what was missing: fixtures without `!`. */
export function required<T>(value: T | undefined | null, what: string): T {
  if (value === undefined || value === null) throw new Error(`missing ${what}`);

  return value;
}
