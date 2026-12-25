import type { IconName } from '../icons/paths.ts';
import { DIRECTIVES, KIND_TITLE, type Mentionable, type MentionKind } from './mentionables.ts';
import { type MentionMatch, searchMentionables } from './mention-search.ts';
import type { RichQuery } from './rich-text.ts';

/**
 * Completion for a directive typed by hand. After `{!@` it lists the directives with their syntax;
 * once the first argument's quote opens (`{!@work-item(id: "CL`) it lists what that kind can cite,
 * and picking one turns the whole directive into its chip.
 */
export type DirectiveQuery = RichQuery & { kind?: MentionKind };

const ICONS: Record<MentionKind, IconName> = {
  agent: 'robot',
  work: 'git-pull-request',
  file: 'file-text',
  doc: 'file-text',
  view: 'eye',
  symbol: 'circuit-board',
  machine: 'algorithm',
  state: 'circle',
  terminal: 'terminal',
  skill: 'wand',
  channel: 'hash',
};

const NAME_STAGE = /(?<!\\)\{!@([a-z-]*)$/;
const VALUE_STAGE = /(?<!\\)\{!@([a-z][a-z-]*)\(([a-z_]+):\s*"([^"\\]*)$/;

/** The directive being typed before the caret in `text`, if any. */
export function directiveAt(
  text: string,
  caret: number,
): { start: number; query: string; kind?: MentionKind } | null {
  const before = text.slice(0, caret);
  const value = VALUE_STAGE.exec(before);

  if (value) {
    const [whole, name, key, typed = ''] = value;
    const entry = Object.entries(DIRECTIVES).find(([, [n, k]]) => n === name && k === key);

    return entry ? { start: caret - whole.length, query: typed, kind: kindOf(entry[0]) } : null;
  }

  const named = NAME_STAGE.exec(before);

  return named ? { start: caret - named[0].length, query: named[1] ?? '' } : null;
}

const kindOf = (key: string): MentionKind | undefined =>
  Object.keys(DIRECTIVES).find((k): k is MentionKind => k === key);

/** The directive at the caret in the field, for the list. */
export function directiveQueryAt(root: HTMLElement): DirectiveQuery | null {
  const selection = root.ownerDocument.getSelection();
  const node = selection?.anchorNode;

  if (!selection?.isCollapsed || !(node instanceof Text) || !root.contains(node)) return null;

  const found = directiveAt(node.data, selection.anchorOffset);

  return found ? { ...found, node, end: selection.anchorOffset } : null;
}

/** A syntax entry of the list, with the text it writes. */
const syntax = new WeakMap<Mentionable, string>();

/** The text picking a syntax entry writes (`{!@work-item(id: "`); undefined for a real mention. */
export const syntaxOf = (m: Mentionable) => syntax.get(m);

function syntaxOptions(query: string): MentionMatch[] {
  return Object.entries(DIRECTIVES)
    .flatMap(([key, [name, arg]]) => {
      const kind = kindOf(key);

      if (!kind || !name.includes(query)) return [];

      const mention: Mentionable = {
        kind,
        id: name,
        label: `${name}(${arg}: "…")`,
        detail: KIND_TITLE[kind],
        icon: ICONS[kind],
      };

      syntax.set(mention, `{!@${name}(${arg}: "`);

      return [{ mention, hits: [] }];
    })
    .sort(
      (a, b) => Number(!a.mention.id.startsWith(query)) - Number(!b.mention.id.startsWith(query)),
    );
}

/** What the list shows for the directive being typed. */
export function directiveOptions(q: DirectiveQuery, mentionables: Mentionable[]): MentionMatch[] {
  if (!q.kind) return syntaxOptions(q.query);

  const kind = q.kind;
  const ofKind = mentionables.filter((m) => m.kind === kind);

  return q.query
    ? searchMentionables(ofKind, q.query)
    : ofKind.slice(0, 30).map((mention) => ({ mention, hits: [] }));
}
