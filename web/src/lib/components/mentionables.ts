import type { IconName } from '../icons/paths.ts';
import {
  type Directive,
  type DirectiveValue,
  formatDirective,
  parseDirectives,
} from './directives.ts';

/** Everything in a project that `@` can cite, so a message or comment can point an agent at it. */
export type MentionKind =
  | 'agent'
  | 'work'
  | 'file'
  | 'doc'
  | 'view'
  | 'symbol'
  | 'machine'
  | 'state'
  | 'terminal'
  | 'skill'
  | 'channel';

export type Mentionable = {
  kind: MentionKind;
  /** What the token carries: `@work:CLUB-28`, `@file:app/build.gradle.kts`; an agent's name. */
  id: string;
  label: string;
  /** A dim second line in the picker (the item's title, a file's folder). */
  detail?: string;
  icon: IconName;
  /** A palette token for the icon alone (a symbol's kind colour). */
  tone?: string;
  href?: string;
  picture?: string | null;
  /** Hints its directive carries after the id (a symbol's `file_name` and `kind`). */
  hints?: Record<string, DirectiveValue>;
  /** Cited by a directive but not found (renamed, deleted): a dim chip with its name. */
  missing?: boolean;
};

export const KIND_TITLE: Record<MentionKind, string> = {
  agent: 'Agents',
  work: 'Work items',
  file: 'Files',
  doc: 'Docs',
  view: 'Views',
  symbol: 'Symbols',
  machine: 'State machines',
  state: 'States & enum cases',
  terminal: 'Terminals',
  skill: 'Skills',
  channel: 'Channels',
};

/** The directive (DESIGN §11.9) each kind is written as, and the argument its id goes in. */
export const DIRECTIVES: Record<MentionKind, [name: string, key: string]> = {
  agent: ['agent', 'id'],
  work: ['work-item', 'id'],
  file: ['file', 'path'],
  doc: ['doc', 'path'],
  view: ['view', 'name'],
  symbol: ['code-reference', 'symbol'],
  machine: ['state-machine', 'name'],
  state: ['state', 'name'],
  terminal: ['terminal', 'id'],
  skill: ['skill', 'name'],
  channel: ['channel', 'name'],
};

/** The text a mention is written as: a directive, `{!@work-item(id: "CLUB-28")!}`. */
export function tokenOf(m: Mentionable): string {
  const [name, key] = DIRECTIVES[m.kind];

  return formatDirective(name, { [key]: m.id, ...m.hints });
}

/** The short form search matches a query against: `Tony` for an agent, `kind:id` for the rest. */
export const shortToken = (m: Mentionable) => (m.kind === 'agent' ? m.label : `${m.kind}:${m.id}`);

/** What a directive cites among the known mentionables; null for one that resolves to nothing. */
export function resolveDirective(d: Directive, all: Mentionable[]): Mentionable | null {
  const entry = Object.entries(DIRECTIVES).find(([, [name]]) => name === d.name);
  const id = entry ? d.args[entry[1][1]] : undefined;

  // An agent written by name alone (by hand, or before ids) goes by the name it has now.
  if (d.name === 'agent' && id === undefined)
    return all.find((m) => m.kind === 'agent' && m.label === String(d.args.name)) ?? null;

  return (entry && all.find((m) => m.kind === entry[0] && m.id === String(id))) ?? null;
}

/** A known kind of directive whose target is gone: still a chip, dim, with the name it gave. */
function missingOf(d: Directive): Mentionable | null {
  const entry = Object.entries(DIRECTIVES).find(([, [name]]) => name === d.name);
  const kind = KINDS.find((k) => k === entry?.[0]);
  const id = entry ? (d.args[entry[1][1]] ?? d.args.name) : undefined;

  if (!kind || id === undefined) return null;

  // The name it was written with, when it gave one (an agent's), reads better than an id.
  return { kind, id: String(id), label: String(d.args.name ?? id), icon: 'link', missing: true };
}

const KINDS = Object.keys(KIND_TITLE).filter((k): k is MentionKind => k in DIRECTIVES);

export type MentionSegment = { text: string } | { mention: Mentionable };

/** `@kind:id` (no trailing punctuation), `@Name`, or a bare work item id (CLUB-28). */
const TOKEN = /@([a-z]+):(\S*[^\s.,;:!?)])|(?<=^|\s)@(\w+)|\b([A-Z][A-Z\d]*-\d+)\b/g;

const resolve = (all: Mentionable[], match: RegExpMatchArray) => {
  const [, kind, id, agent, work] = match;

  if (kind) return all.find((m) => m.kind === kind && m.id === id);

  if (agent) return all.find((m) => m.kind === 'agent' && m.label === agent);

  return all.find((m) => m.kind === 'work' && m.id === work);
};

/**
 * Splits text at each mention of something known: a directive, or the short forms people type
 * (`@Tony`, `@work:CLUB-28`, a bare CLUB-28). Unknown ones stay text, as written.
 */
export function linkMentions(text: string, all: Mentionable[]): MentionSegment[] {
  if (all.length === 0) return [{ text }];

  const segments = parseDirectives(text).flatMap((segment): MentionSegment[] => {
    if ('text' in segment) return linkShort(segment.text, all);

    const mention = resolveDirective(segment.directive, all) ?? missingOf(segment.directive);

    // A directive nothing here knows how to show reads as its first value, never as its syntax.
    return [
      mention ? { mention } : { text: String(Object.values(segment.directive.args)[0] ?? '') },
    ];
  });

  return segments.reduce<MentionSegment[]>((out, segment) => {
    const last = out.at(-1);

    if (last && 'text' in last && 'text' in segment)
      out[out.length - 1] = { text: last.text + segment.text };
    else out.push(segment);

    return out;
  }, []);
}

/** The short forms only (`@Tony`, `@work:CLUB-28`, CLUB-28); directives stay text. */
export function linkShort(text: string, all: Mentionable[]): MentionSegment[] {
  const segments: MentionSegment[] = [];
  let last = 0;

  for (const match of text.matchAll(TOKEN)) {
    const mention = resolve(all, match);

    if (!mention) continue;

    if (match.index > last) segments.push({ text: text.slice(last, match.index) });

    segments.push({ mention });
    last = match.index + match[0].length;
  }

  if (last < text.length) segments.push({ text: text.slice(last) });

  return segments;
}
