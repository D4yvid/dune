import type { WorkItem } from '../proto/index.ts';
import type { LocalStore } from './local-store.ts';
import { detailOf } from './work-items-details.ts';
import { clubWorkItems } from './work-items-seed.ts';

/** A work item as the daemon sends it, plus when it last changed (frontend-only until dune-proto has it). */
export type WorkItemEntry = WorkItem & { updated_at: number; labels: string[] };

/** What the owner can change on an item from its side column or the board. */
export type WorkItemEdit = Partial<
  Pick<WorkItemEntry, 'state' | 'team_id' | 'priority' | 'assignee' | 'labels' | 'kind'>
>;

export type WorkReply = {
  id: string;
  who: string;
  at: number;
  body: string;
  /** Who reacted, by reaction icon. */
  reactions?: Record<string, string[]>;
};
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
  /** Changes an item's fields (the board's drag and drop, the side column's selects). */
  update(id: string, edit: WorkItemEdit): void;
  /** A new comment, or a reply when `replyTo` names a comment. */
  comment(id: string, body: string, replyTo?: string): void;
  /** Adds the owner's reaction to a comment or a reply, or takes it back. */
  react(commentId: string, reaction: string): void;
  subscribe(listener: () => void): () => void;
};

const KEY = 'dune.work-items';

/** The timeline line for a change: "moved it to review", "set the priority to 2". */
const describeEdit = (edit: WorkItemEdit) => {
  if (edit.state) return `moved it to ${edit.state.replace('_', ' ')}`;

  if (edit.kind) return `made it a ${edit.kind}`;

  if (edit.labels) return `set the labels to ${edit.labels.join(', ') || 'none'}`;

  if (edit.priority !== undefined) return 'changed the priority';

  if (edit.assignee !== undefined)
    return edit.assignee ? `assigned it to ${edit.assignee}` : 'unassigned it';

  return edit.team_id
    ? `moved it to the ${edit.team_id.replace(/^[^-]+-/, '')} team`
    : 'changed it';
};

type Saved = {
  edits: Record<string, { fields: WorkItemEdit; at: number }>;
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
      edits: raw.edits ?? {},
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
      const { edits } = saved();

      return seed()
        .filter((w) => w.project_id === projectId)
        .map((w) => {
          const e = edits[w.id];

          return e ? { ...w, ...e.fields, updated_at: e.at } : w;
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
                replies: [...a.replies, ...(replies[a.id] ?? [])].map((r, i) => ({
                  ...r,
                  id: r.id ?? `${a.id}-r${i}`,
                  reactions: { ...r.reactions, ...reactions[r.id] },
                })),
                reactions: { ...a.reactions, ...reactions[a.id] },
              }
            : a,
        )
        .toSorted((a, b) => a.at - b.at);
    },
    update(id, edit) {
      const s = saved();
      const event: WorkActivity = {
        kind: 'event',
        id: `${id}-edit-${now()}`,
        who: OWNER,
        at: now(),
        text: describeEdit(edit),
      };

      const fields = { ...s.edits[id]?.fields, ...edit };

      save({
        ...s,
        edits: { ...s.edits, [id]: { fields, at: now() } },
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
            [replyTo]: [
              ...(s.replies[replyTo] ?? []),
              { id: `${replyTo}-r${now()}`, who: OWNER, at: now(), body },
            ],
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
      const said = seed()
        .flatMap((w) => detailOf(w.id, now()).activity)
        .flatMap((a) => (a.kind === 'comment' ? [a, ...a.replies] : []));

      const base = said.find((a) => a.id === commentId)?.reactions;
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
