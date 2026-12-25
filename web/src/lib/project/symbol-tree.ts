import type { CodeSymbol, SymbolKind } from '../adapters/workspace.ts';
import type { IconName } from '../icons/paths.ts';

/** A container (class, struct, …) and its members, or a file's loose functions. */
export type SymbolSection = {
  head: CodeSymbol | null;
  /** The container's file, or for loose symbols the file of the first one. */
  file: string;
  /** For loose symbols: the package or namespace that reaches them. */
  namespace: string | null;
  members: CodeSymbol[];
};

export const CONTAINERS: ReadonlySet<string> = new Set([
  'module',
  'class',
  'struct',
  'interface',
  'enum',
]);

export const KIND_ICON: Record<SymbolKind, IconName> = {
  module: 'box',
  class: 'letter-c-circle',
  struct: 'letter-s-circle',
  interface: 'letter-i-circle',
  enum: 'letter-e-circle',
  enum_case: 'letter-v-circle',
  method: 'letter-m-circle',
  function: 'letter-f-circle',
  field: 'letter-p-circle',
  constant: 'letter-k-circle',
};

/** Each kind's color, as a palette token. */
export const KIND_COLOR: Record<SymbolKind, string> = {
  module: 'var(--fg)',
  class: 'var(--yellow)',
  struct: 'var(--orange)',
  interface: 'var(--blue)',
  enum: 'var(--aqua)',
  enum_case: 'var(--aqua)',
  method: 'var(--purple)',
  function: 'var(--purple)',
  field: 'var(--green)',
  constant: 'var(--red)',
};

/** Every kind, in the order the filter lists them. */
export const SYMBOL_KINDS: SymbolKind[] = [
  'module',
  'class',
  'struct',
  'interface',
  'enum',
  'enum_case',
  'function',
  'method',
  'field',
  'constant',
];

export const KIND_LABEL: Record<SymbolKind, string> = {
  module: 'Modules',
  class: 'Classes',
  struct: 'Structs',
  interface: 'Interfaces',
  enum: 'Enums',
  enum_case: 'Enum cases',
  method: 'Methods',
  function: 'Functions',
  field: 'Fields',
  constant: 'Constants',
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
  `${s.name} ${s.kind} ${s.signature ?? ''} ${s.namespace ?? ''} ${s.file}`.toLowerCase();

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
export function symbolSections(symbols: CodeSymbol[], query: string, kind = ''): SymbolSection[] {
  const sections = groupSections(symbols, query);

  if (!kind) return sections;

  if (CONTAINERS.has(kind)) return sections.filter((s) => s.head?.kind === kind);

  return sections
    .map((s) => ({ ...s, members: s.members.filter((m) => m.kind === kind) }))
    .filter((s) => s.members.length > 0);
}

function groupSections(symbols: CodeSymbol[], query: string): SymbolSection[] {
  const heads = symbols.filter((s) => CONTAINERS.has(s.kind));
  const owner = (s: CodeSymbol) => heads.find((h) => s.name.startsWith(`${h.name}.`)) ?? null;
  const sections: SymbolSection[] = heads.map((head) => ({
    head,
    file: head.file,
    namespace: null,
    members: [],
  }));

  const loose = new Map<string, SymbolSection>();

  for (const s of symbols) {
    if (CONTAINERS.has(s.kind)) continue;

    const head = owner(s);
    const section = head ? sections.find((x) => x.head === head) : undefined;

    if (section) {
      section.members.push(s);
    } else {
      const key = s.namespace ?? s.file;
      const bucket = loose.get(key) ?? {
        head: null,
        file: s.file,
        namespace: s.namespace ?? null,
        members: [],
      };

      bucket.members.push(s);
      loose.set(key, bucket);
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
