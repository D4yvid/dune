import type { DocEntry } from '../adapters/workspace.ts';

export type DocHit = { doc: DocEntry; snippet: string | null };

/** The markdown as plain lines: no headings, list marks, emphasis or code ticks. */
const plainLines = (markdown: string) =>
  markdown
    .split('\n')
    .map((line) =>
      line
        .replace(/^\s*(#+|[-*+]|\d+\.)\s+/, '')
        .replace(/[*_`]/g, '')
        .trim(),
    )
    .filter(Boolean);

/** Docs whose title or text has the query, ignoring case; title matches first. */
export function searchDocs(docs: DocEntry[], query: string): DocHit[] {
  const needle = query.trim().toLowerCase();

  if (needle === '') return [];

  const hits = docs.flatMap((doc) => {
    const inTitle = doc.title.toLowerCase().includes(needle);
    const line = plainLines(doc.markdown).find((l) => l.toLowerCase().includes(needle)) ?? null;

    return inTitle || line ? [{ doc, snippet: line, inTitle }] : [];
  });

  return hits
    .sort((a, b) => Number(b.inTitle) - Number(a.inTitle))
    .map(({ doc, snippet }) => ({ doc, snippet }));
}
