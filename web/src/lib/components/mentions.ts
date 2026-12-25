import type { Agent } from '../proto/Agent.ts';
import type { MessagePart } from '../proto/MessagePart.ts';

/** The `@word` that ends at the caret, if the `@` starts a word. */
export function findQuery(text: string, caret: number): { start: number; query: string } | null {
  const match = /(^|\s)@(\w*)$/.exec(text.slice(0, caret));

  if (!match) return null;

  const query = match[2] ?? '';

  return { start: caret - query.length - 1, query };
}

/** Agents whose name starts with the query, case ignored. */
export function matching(agents: Agent[], query: string): Agent[] {
  const lower = query.toLowerCase();

  return agents.filter((a) => a.name.toLowerCase().startsWith(lower));
}

/** Splits text into mention parts for known `@Name`s and text parts for the rest. */
export function toParts(text: string, agents: Agent[]): MessagePart[] {
  const known = new Set(agents.map((a) => a.name));
  const parts: MessagePart[] = [];
  let rest = '';

  for (const piece of text.split(/((?<=^|\s)@\w+)/)) {
    const name = piece.slice(1);

    if (piece.startsWith('@') && known.has(name)) {
      if (rest) parts.push({ kind: 'text', text: rest });

      parts.push({ kind: 'mention', agent: name });
      rest = '';
    } else {
      rest += piece;
    }
  }

  if (rest) parts.push({ kind: 'text', text: rest });

  return parts;
}
