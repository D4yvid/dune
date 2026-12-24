import { createRawSnippet } from 'svelte';

/** A children snippet holding plain text, for component tests. */
export const text = (value: string) =>
  createRawSnippet(() => ({ render: () => `<span>${value}</span>` }));
