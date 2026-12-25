import type { CodeSymbol, SymbolKind } from '../adapters/workspace.ts';
import type { IconName } from '../icons/paths.ts';

/** A container (class, struct, …) and its members, or a file's loose functions. */
export type SymbolSection = {
  head: CodeSymbol | null;
  /** For a section with no container: the file its loose symbols live in. */
  file: string;
  members: CodeSymbol[];
};

const CONTAINERS: ReadonlySet<SymbolKind> = new Set(['class', 'struct', 'interface', 'enum']);

export const KIND_ICON: Record<SymbolKind, IconName> = {
  class: 'letter-c-circle',
  struct: 'letter-s-circle',
  interface: 'letter-i-circle',
  enum: 'letter-e-circle',
  method: 'letter-m-circle',
  function: 'letter-f-circle',
  field: 'letter-p-circle',
  constant: 'letter-k-circle',
};

/** `LoginManager.start` → `start`. */
export const shortName = (s: CodeSymbol) => s.name.slice(s.name.lastIndexOf('.') + 1);

/** Letters of `needle` in order inside `hay`: `lgm` finds `LoginManager`. */
function subsequence(needle: string, hay: string): boolean {
  let i = 0;

  for (const ch of hay) {
    if (ch === needle[i]) i++;

    if (i === needle.length) return true;
  }

  return needle.length === 0;
}

const haystack = (s: CodeSymbol) =>
  `${s.name} ${s.kind} ${s.signature ?? ''} ${s.file}`.toLowerCase();

/** Every word of the query is in the symbol's name, kind, signature or file, or spells its name in order. */
export function matches(s: CodeSymbol, query: string): boolean {
  const hay = haystack(s);
  const name = shortName(s).toLowerCase();

  return query
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean)
    .every((word) => hay.includes(word) || subsequence(word, name));
}

/**
 * Sections in file order. A container that matches keeps all its members; one
 * that does not keeps the members that match, and drops out with none.
 */
export function symbolSections(symbols: CodeSymbol[], query: string): SymbolSection[] {
  const heads = symbols.filter((s) => CONTAINERS.has(s.kind));
  const owner = (s: CodeSymbol) => heads.find((h) => s.name.startsWith(`${h.name}.`)) ?? null;
  const sections: SymbolSection[] = heads.map((head) => ({ head, file: head.file, members: [] }));
  const loose = new Map<string, SymbolSection>();

  for (const s of symbols) {
    if (CONTAINERS.has(s.kind)) continue;

    const head = owner(s);
    const section = head ? sections.find((x) => x.head === head) : undefined;

    if (section) {
      section.members.push(s);
    } else {
      const bucket = loose.get(s.file) ?? { head: null, file: s.file, members: [] };
      bucket.members.push(s);
      loose.set(s.file, bucket);
    }
  }

  return [...sections, ...loose.values()]
    .map((section) => {
      if (!query.trim() || (section.head && matches(section.head, query))) return section;

      return { ...section, members: section.members.filter((m) => matches(m, query)) };
    })
    .filter(
      (section) =>
        section.members.length > 0 ||
        (section.head && (!query.trim() || matches(section.head, query))),
    );
}
