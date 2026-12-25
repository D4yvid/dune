import type { WorkItem, WorkItemState } from '../proto/index.ts';
import type { LocalStore } from './local-store.ts';
import { detailOf } from './work-items-details.ts';
import { clubWorkItems } from './work-items-seed.ts';

/** A work item as the daemon sends it, plus when it last changed (frontend-only until dune-proto has it). */
export type WorkItemEntry = WorkItem & { updated_at: number };

export type WorkReply = { who: string; at: number; body: string };
/** What happened to an item: a line (created, moved) or a comment with its replies. */
export type WorkActivity =
  | { kind: 'event'; id: string; who: string; at: number; text: string }
  | {
      kind: 'comment';
      id: string;
      who: string;
      at: number;
      body: string;
      replies: WorkReply[];
      /** Who reacted, by reaction icon. */
      reactions?: Record<string, string[]>;
    };

/** The reactions a comment can get, as pixel icon names. */
export const REACTIONS = ['thumbs-up', 'heart', 'fire', 'check', 'eye', 'smile'] as const;

export type WorkItemsAdapter = {
  list(projectId: string): WorkItemEntry[];
  /** The item's description, in markdown. */
  description(id: string): string;
  activity(id: string): WorkActivity[];
  /** Moves an item to another state (the board's drag and drop, the side column). */
  move(id: string, state: WorkItemState): void;
  /** A new comment, or a reply when `replyTo` names a comment. */
  comment(id: string, body: string, replyTo?: string): void;
  /** Adds the owner's reaction to a comment, or takes it back. */
  react(commentId: string, reaction: string): void;
  subscribe(listener: () => void): () => void;
};

const KEY = 'dune.work-items';
type Saved = {
  moves: Record<string, { state: WorkItemState; at: number }>;
  added: Record<string, WorkActivity[]>;
  replies: Record<string, WorkReply[]>;
  reactions: Record<string, Record<string, string[]>>;
};
const OWNER = 'you';

/** The seed, with the owner's moves and comments kept in the browser until the daemon has `work_item.*`. */
export function localWorkItems(store: LocalStore, now: () => number = Date.now): WorkItemsAdapter {
  const listeners = new Set<() => void>();
  const saved = (): Saved => {
    const raw = store.get<Partial<Saved>>(KEY) ?? {};

    return {
      moves: raw.moves ?? {},
      added: raw.added ?? {},
      replies: raw.replies ?? {},
      reactions: raw.reactions ?? {},
    };
  };

  const save = (next: Saved) => {
    store.set(KEY, next);
    for (const listener of listeners) listener();
  };

  const seed = () => clubWorkItems(now());

  return {
    list(projectId) {
      const { moves } = saved();

      return seed()
        .filter((w) => w.project_id === projectId)
        .map((w) => {
          const m = moves[w.id];

          return m ? { ...w, state: m.state, updated_at: m.at } : w;
        });
    },
    description: (id) => detailOf(id, now()).description,
    activity(id) {
      const { added, replies, reactions } = saved();
      const detail = detailOf(id, now()).activity;
      const item = seed().find((w) => w.id === id);
      const first = Math.min(item?.updated_at ?? now(), ...detail.map((a) => a.at));
      const created: WorkActivity[] = item
        ? [
            {
              kind: 'event',
              id: `${id}-created`,
              who: item.creator,
              at: first - 60_000,
              text: 'created the item',
            },
          ]
        : [];

      return [...created, ...detail, ...(added[id] ?? [])]
        .map((a) =>
          a.kind === 'comment'
            ? {
                ...a,
                replies: [...a.replies, ...(replies[a.id] ?? [])],
                reactions: { ...a.reactions, ...reactions[a.id] },
              }
            : a,
        )
        .toSorted((a, b) => a.at - b.at);
    },
    move(id, state) {
      const s = saved();
      const event: WorkActivity = {
        kind: 'event',
        id: `${id}-move-${now()}`,
        who: OWNER,
        at: now(),
        text: `moved it to ${state.replace('_', ' ')}`,
      };

      save({
        ...s,
        moves: { ...s.moves, [id]: { state, at: now() } },
        added: { ...s.added, [id]: [...(s.added[id] ?? []), event] },
      });
    },
    comment(id, body, replyTo) {
      const s = saved();

      if (replyTo) {
        save({
          ...s,
          replies: {
            ...s.replies,
            [replyTo]: [...(s.replies[replyTo] ?? []), { who: OWNER, at: now(), body }],
          },
        });

        return;
      }

      const comment: WorkActivity = {
        kind: 'comment',
        id: `${id}-c-${now()}`,
        who: OWNER,
        at: now(),
        body,
        replies: [],
      };

      save({ ...s, added: { ...s.added, [id]: [...(s.added[id] ?? []), comment] } });
    },
    react(commentId, reaction) {
      const s = saved();
      const seeded = seed()
        .flatMap((w) => detailOf(w.id, now()).activity)
        .find((a) => a.id === commentId);

      const base = seeded?.kind === 'comment' ? seeded.reactions : undefined;
      const current = { ...base, ...s.reactions[commentId] };
      const who = current[reaction] ?? [];
      const next = who.includes(OWNER) ? who.filter((w) => w !== OWNER) : [...who, OWNER];
      save({ ...s, reactions: { ...s.reactions, [commentId]: { ...current, [reaction]: next } } });
    },
    subscribe(listener) {
      listeners.add(listener);

      return () => listeners.delete(listener);
    },
  };
}
