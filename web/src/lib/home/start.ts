import type { ConversationsAdapter } from '../adapters/conversations.ts';

/**
 * Starts a conversation without a project: creates it, sends the first
 * message (the reply arrives through the adapter's subscribers) and opens it.
 * Returns a starter that ignores calls while one is still opening.
 */
export function starter(
  conversations: ConversationsAdapter,
  open: (path: string) => Promise<unknown>,
  onbusy: (busy: boolean) => void = () => {},
) {
  let starting = false;

  return async (body: string, agent: string) => {
    if (starting) return;

    starting = true;
    onbusy(true);
    const conversation = conversations.create(agent, body);
    void conversations.send(conversation.id, body, () => {});

    try {
      await open(`/c/${conversation.id}`);
    } finally {
      starting = false;
      onbusy(false);
    }
  };
}
