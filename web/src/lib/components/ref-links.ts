/** A work item a message can cite by its id (CLUB-28). */
export type RefLink = { id: string; title: string; href: string };
export type RefSegment = { text: string } | { ref: RefLink };

const ID = /\b[A-Z][A-Z\d]*-\d+\b/g;

/** Splits text at each id of a known work item; unknown ids stay text. */
export function linkRefs(text: string, refs: RefLink[]): RefSegment[] {
  if (refs.length === 0) return [{ text }];

  const segments: RefSegment[] = [];
  let last = 0;

  for (const match of text.matchAll(ID)) {
    const ref = refs.find((r) => r.id === match[0]);

    if (!ref) continue;

    if (match.index > last) segments.push({ text: text.slice(last, match.index) });

    segments.push({ ref });
    last = match.index + match[0].length;
  }

  if (last < text.length) segments.push({ text: text.slice(last) });

  return segments;
}
