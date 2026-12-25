import type { LocalStore } from './local-store.ts';
import { newId } from './new-id.ts';

/**
 * Conversations without a project (Home). The generated proto has no type
 * for them yet (its Thread needs a project), so they are defined here until
 * the daemon implements them.
 */
export type Conversation = { id: string; title: string; agent: string; createdAt: number };

/** `author` is 'owner' or the engine id of the agent that answered. */
export type ChatMessage = {
  id: string;
  conversationId: string;
  author: 'owner' | (string & {});
  body: string;
  at: number;
};

export type ConversationsAdapter = {
  /** Newest first. */
  list(): Conversation[];
  get(id: string): Conversation | null;
  messages(id: string): ChatMessage[];
  create(agent: string, body: string): Conversation;
  send(id: string, body: string, onMessage: (message: ChatMessage) => void): Promise<void>;
  /** Called after any change (new conversation or message); returns the way to stop. */
  subscribe(listener: () => void): () => void;
};

/** How long the simulated agent takes to answer. */
export const REPLY_MS = 600;

const KEY = 'conversations';
const TITLE_MAX = 60;
const DAY = 86_400_000;

type Saved = { list: Conversation[]; messages: Record<string, ChatMessage[]> };

const EMPTY: Saved = { list: [], messages: {} };

function samples(now: number): Saved {
  const make = (id: string, title: string, agent: string, ago: number): Conversation => ({
    id,
    title,
    agent,
    createdAt: now - ago,
  });

  const list = [
    make('sample-1', 'Regex for semver tags', 'claude-code', 2 * 3_600_000),
    make('sample-2', 'Compare bubblewrap and nsjail', 'codex', DAY),
    make('sample-3', 'Draft the release notes', 'claude-code', 3 * DAY),
    make('sample-4', 'Nix flake for a Zig project', 'antigravity', 20 * DAY),
  ];

  const messages = Object.fromEntries(
    list.map((c) => [
      c.id,
      [
        { id: `${c.id}-1`, conversationId: c.id, author: 'owner', body: c.title, at: c.createdAt },
        {
          id: `${c.id}-2`,
          conversationId: c.id,
          author: c.agent,
          body: 'Here is a first take. Tell me what to change.',
          at: c.createdAt + REPLY_MS,
        },
      ],
    ]),
  );

  return { list, messages };
}

const titleOf = (body: string) => (body.trim().split('\n')[0] ?? '').trim().slice(0, TITLE_MAX);

export function localConversations(
  store: LocalStore,
  options: { now?: () => number; seed?: boolean } = {},
): ConversationsAdapter {
  const now = options.now ?? Date.now;
  const listeners = new Set<() => void>();
  const save = (value: Saved) => {
    store.set(KEY, value);
    for (const listener of listeners) listener();
  };

  const load = (): Saved => {
    const saved = store.get<Saved>(KEY);

    if (saved) return saved;

    const first = options.seed === false ? EMPTY : samples(now());
    store.set(KEY, first);

    return first;
  };

  const append = (message: ChatMessage) => {
    const saved = load();
    const thread = saved.messages[message.conversationId] ?? [];
    save({
      ...saved,
      messages: { ...saved.messages, [message.conversationId]: [...thread, message] },
    });
  };

  const get = (id: string) => load().list.find((c) => c.id === id) ?? null;

  return {
    subscribe(listener) {
      listeners.add(listener);

      return () => listeners.delete(listener);
    },
    list: () => [...load().list].sort((a, b) => b.createdAt - a.createdAt),
    get,
    messages: (id) => load().messages[id] ?? [],
    create(agent, body) {
      const conversation = {
        id: newId(),
        title: titleOf(body),
        agent,
        createdAt: now(),
      };

      const saved = load();
      save({ ...saved, list: [...saved.list, conversation] });

      return conversation;
    },
    send(id, body, onMessage) {
      const conversation = get(id);

      if (!conversation) return Promise.resolve();

      const mine: ChatMessage = {
        id: newId(),
        conversationId: id,
        author: 'owner',
        body,
        at: now(),
      };

      append(mine);
      onMessage(mine);

      return new Promise((resolve) => {
        setTimeout(() => {
          const reply: ChatMessage = {
            id: newId(),
            conversationId: id,
            author: conversation.agent,
            body: 'Got it. This is a simulated reply until the daemon runs real agents.',
            at: now(),
          };

          append(reply);
          onMessage(reply);
          resolve();
        }, REPLY_MS);
      });
    },
  };
}
