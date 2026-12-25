import type { WorkItem, WorkItemState } from '../proto/index.ts';
import type { LocalStore } from './local-store.ts';
import { clubWorkItems } from './work-items-seed.ts';

/** A work item as the daemon sends it, plus when it last changed (frontend-only until dune-proto has it). */
export type WorkItemEntry = WorkItem & { updated_at: number };

export type WorkItemsAdapter = {
  list(projectId: string): WorkItemEntry[];
  /** Moves an item to another state (the board's drag and drop). */
  move(id: string, state: WorkItemState): void;
  subscribe(listener: () => void): () => void;
};

const KEY = 'dune.work-item-moves';

/** The seed, with the owner's moves kept in the browser until the daemon has `work_item.update`. */
export function localWorkItems(store: LocalStore, now: () => number = Date.now): WorkItemsAdapter {
  const listeners = new Set<() => void>();
  const moves = () => store.get<Record<string, { state: WorkItemState; at: number }>>(KEY) ?? {};

  return {
    list(projectId) {
      const moved = moves();

      return clubWorkItems(now())
        .filter((w) => w.project_id === projectId)
        .map((w) => {
          const m = moved[w.id];

          return m ? { ...w, state: m.state, updated_at: m.at } : w;
        });
    },
    move(id, state) {
      store.set(KEY, { ...moves(), [id]: { state, at: now() } });
      for (const listener of listeners) listener();
    },
    subscribe(listener) {
      listeners.add(listener);

      return () => listeners.delete(listener);
    },
  };
}
