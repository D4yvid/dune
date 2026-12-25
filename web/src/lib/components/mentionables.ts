import type { IconName } from '../icons/paths.ts';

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
  href?: string;
  picture?: string | null;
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

const KIND_ORDER = Object.keys(KIND_TITLE);

/** The text a mention is written as: `@Tony` for an agent, `@kind:id` for anything else. */
export const tokenOf = (m: Mentionable) => (m.kind === 'agent' ? `@${m.id}` : `@${m.kind}:${m.id}`);

/** Every character of the query appears in the text, in order: `whastate` finds `(wha)tsappmessage.(state)`. */
const inOrder = (query: string, text: string) => {
  let at = 0;

  for (const char of query) {
    at = text.indexOf(char, at) + 1;

    if (at === 0) return false;
  }

  return true;
};

/** Mentionables matching what follows the `@`: starts with it, then contains it, then has its letters in order; grouped by kind. */
export function searchMentionables(all: Mentionable[], query: string, limit = 12): Mentionable[] {
  const q = query.toLowerCase();
  const score = (m: Mentionable) => {
    const label = m.label.toLowerCase();
    const token = tokenOf(m).slice(1).toLowerCase();

    if (label.startsWith(q) || token.startsWith(q)) return 0;

    if (label.includes(q) || token.includes(q)) return 1;

    return inOrder(q, label) || inOrder(q, token) ? 2 : -1;
  };

  return all
    .map((m) => ({ m, s: score(m) }))
    .filter(({ s }) => s >= 0)
    .toSorted((a, b) => a.s - b.s || KIND_ORDER.indexOf(a.m.kind) - KIND_ORDER.indexOf(b.m.kind))
    .slice(0, limit)
    .map(({ m }) => m)
    .toSorted((a, b) => KIND_ORDER.indexOf(a.kind) - KIND_ORDER.indexOf(b.kind));
}

export type MentionSegment = { text: string } | { mention: Mentionable };

/** `@kind:id` (no trailing punctuation), `@Name`, or a bare work item id (CLUB-28). */
const TOKEN = /@([a-z]+):(\S*[^\s.,;:!?)])|(?<=^|\s)@(\w+)|\b([A-Z][A-Z\d]*-\d+)\b/g;

const resolve = (all: Mentionable[], match: RegExpMatchArray) => {
  const [, kind, id, agent, work] = match;

  if (kind) return all.find((m) => m.kind === kind && m.id === id);

  if (agent) return all.find((m) => m.kind === 'agent' && m.id === agent);

  return all.find((m) => m.kind === 'work' && m.id === work);
};

/** Splits text at each mention of something known; unknown tokens stay text. */
export function linkMentions(text: string, all: Mentionable[]): MentionSegment[] {
  if (all.length === 0) return [{ text }];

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
