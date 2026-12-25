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

/** The text a mention is written as: `@Tony` for an agent, `@kind:id` for anything else. */
export const tokenOf = (m: Mentionable) => (m.kind === 'agent' ? `@${m.id}` : `@${m.kind}:${m.id}`);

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
