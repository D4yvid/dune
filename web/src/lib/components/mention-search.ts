import { KIND_TITLE, type Mentionable, type MentionKind, tokenOf } from './mentionables.ts';

/** A search result: the mention and which characters of its label matched, to highlight them. */
export type MentionMatch = { mention: Mentionable; hits: number[] };

type Hit = { score: number; hits: number[] };

const KINDS = Object.keys(KIND_TITLE) as MentionKind[];
const wordsOf = (title: string) =>
  title
    .toLowerCase()
    .split(/[^a-z]+/)
    .filter(Boolean);

/** What a category answers to: its id, its title, each word of it, and its initials (sm, wi). */
const ALIASES = Object.fromEntries(
  KINDS.map((k) => {
    const words = wordsOf(KIND_TITLE[k]);

    return [
      k,
      {
        names: [k, KIND_TITLE[k].toLowerCase(), ...words],
        initials: words.map((w) => w[0]).join(''),
      },
    ];
  }),
) as Record<MentionKind, { names: string[]; initials: string }>;

const range = (from: number, to: number) => Array.from({ length: to - from }, (_, i) => from + i);

const wordStart = (text: string, i: number) => {
  const prev = text[i - 1] ?? '';
  const char = text[i] ?? '';

  return (
    i === 0 ||
    /[^a-z\d]/i.test(prev) ||
    (char !== char.toLowerCase() && prev === prev.toLowerCase())
  );
};

/** Prefix, then substring, then the letters in order with one slip allowed per five letters. */
export function matchText(query: string, text: string): Hit | null {
  const t = text.toLowerCase();

  if (query === '') return { score: 0, hits: [] };

  if (t.startsWith(query)) return { score: 1000 - t.length, hits: range(0, query.length) };

  const at = t.indexOf(query);

  if (at >= 0) return { score: 800 - at, hits: range(at, at + query.length) };

  const hits: number[] = [];
  let from = 0;

  for (const char of query) {
    const i = t.indexOf(char, from);

    if (i >= 0) {
      hits.push(i);
      from = i + 1;
    }
  }

  const missed = query.length - hits.length;

  if (missed > Math.floor(query.length / 5)) return null;

  const starts = hits.filter((i) => wordStart(text, i)).length;
  const runs = hits.filter((i, k) => hits[k - 1] === i - 1).length;

  return { score: 400 + starts * 20 + runs * 10 - missed * 100 - (hits.at(-1) ?? 0), hits };
}

/** Where a typed query can split into a category and the rest: before a capital that starts a word, or a separator. */
const boundaries = (query: string) =>
  range(1, query.length + 1).filter((i) => {
    const char = query[i] ?? '';
    const prev = query[i - 1] ?? '';
    const next = query[i + 1] ?? '';
    const capital = /[A-Z]/.test(char) && (/[a-z]/.test(prev) || /[a-z]/.test(next));

    return i === query.length || capital || /[:\s.]/.test(char);
  });

const kindsFor = (prefix: string): MentionKind[] => {
  const p = prefix.toLowerCase();

  if (p.length < 2) return [];

  return KINDS.filter(
    (k) => ALIASES[k].initials === p || ALIASES[k].names.some((n) => n.startsWith(p)),
  );
};

const matchMention = (query: string, m: Mentionable): Hit | null => {
  const label = matchText(query, m.label);
  const token = matchText(query, tokenOf(m).slice(1));

  if (label && (!token || label.score >= token.score - 50)) return label;

  return token ? { score: token.score - 50, hits: [] } : null;
};

/**
 * The @ search: matches label or token by prefix, substring or letters in order; a leading category
 * (`Sta`, `SM`, `Work`, `Fi`, `States`) before a capital or `:` narrows to that kind and ranks it first.
 * Results come grouped by kind, groups in the order of their best match.
 */
export function searchMentionables(all: Mentionable[], query: string, limit = 12): MentionMatch[] {
  const plain = query.toLowerCase();
  const splits = boundaries(query).flatMap((i) => {
    const kinds = kindsFor(query.slice(0, i));

    return kinds.length
      ? [
          {
            kinds,
            rest: query
              .slice(i)
              .replace(/^[:\s.]/, '')
              .toLowerCase(),
          },
        ]
      : [];
  });

  const scored = all.flatMap((mention, order) => {
    let best = matchMention(plain, mention);

    for (const { kinds, rest } of splits) {
      if (!kinds.includes(mention.kind)) continue;

      const hit = matchMention(rest, mention);

      if (hit && (!best || hit.score + 300 > best.score))
        best = { score: hit.score + 300, hits: hit.hits };
    }

    return best ? [{ mention, hits: best.hits, score: best.score, order }] : [];
  });

  const top = scored.toSorted((a, b) => b.score - a.score || a.order - b.order).slice(0, limit);
  const rank = new Map<MentionKind, number>();

  top.forEach((m, i) => {
    if (!rank.has(m.mention.kind)) rank.set(m.mention.kind, i);
  });

  return top
    .toSorted((a, b) => (rank.get(a.mention.kind) ?? 0) - (rank.get(b.mention.kind) ?? 0))
    .map(({ mention, hits }) => ({ mention, hits }));
}
