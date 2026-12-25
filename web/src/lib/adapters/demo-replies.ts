import type { Message, MessagePart } from '../proto/index.ts';
import { newId } from './new-id.ts';

type Edit = (posted: Message[]) => Message[];

/**
 * The local demo's agents: each one a message mentions reads it and answers "Beleza" a moment later,
 * one after another, so the app feels alive without a daemon.
 */
export function simulateReplies(
  posted: Message,
  apply: (edit: Edit) => void,
  now: () => number,
  wait: (run: () => void, ms: number) => unknown = setTimeout,
): void {
  const agents = [...new Set(posted.parts.flatMap((p) => (p.kind === 'mention' ? [p.agent] : [])))];

  agents.forEach((agent, i) => {
    wait(
      () =>
        apply((list) => [
          ...list.map((m) =>
            m.id === posted.id ? { ...m, seen_by: [...new Set([...m.seen_by, agent])] } : m,
          ),
          {
            id: newId(),
            thread_id: posted.thread_id,
            author: agent,
            at: now(),
            parts: [{ kind: 'text', text: 'Beleza' }],
            seen_by: [],
          },
        ]),
      900 + i * 700,
    );
  });
}

/** The owner's message, kept in the browser, and the mentioned agents' replies after it. */
export function postLocally(
  threadId: string,
  parts: MessagePart[],
  now: () => number,
  read: () => Message[],
  write: (posted: Message[]) => void,
): Message {
  const posted: Message = {
    id: newId(),
    thread_id: threadId,
    author: 'owner',
    at: now(),
    parts,
    seen_by: [],
  };

  write([...read(), posted]);
  simulateReplies(posted, (edit) => write(edit(read())), now);

  return posted;
}
