import { agentId } from './agent-ids.ts';
import type { LocalStore } from './local-store.ts';
import type { WorkspaceAdapter } from './workspace.ts';

/** Renaming and removing an agent: the owner's management of the roster. */
export type AgentAdminAdapter = {
  /** Gives `from` a new name; refuses an empty name or one another agent has, in words. */
  rename(projectId: string, from: string, to: string): string | null;
  remove(projectId: string, name: string): void;
  /** The id of the agent now called `name`: the same before and after a rename. */
  idOf(projectId: string, name: string): string;
};

type Changes = { renamed: Record<string, string>; removed: string[] };

const KEY = 'dune.agent-changes';

/**
 * The workspace with the owner's roster changes on top: renamed agents carry their new name,
 * removed ones are gone. In the browser until the daemon has `agent.rename` and `agent.remove`.
 */
export function withAgentChanges(
  base: WorkspaceAdapter,
  store: LocalStore,
): { workspace: WorkspaceAdapter; admin: AgentAdminAdapter } {
  const listeners = new Set<() => void>();
  const changes = (): Changes => ({
    renamed: {},
    removed: [],
    ...store.get<Partial<Changes>>(KEY),
  });

  const save = (next: Changes) => {
    store.set(KEY, next);

    for (const listener of listeners) listener();
  };

  const key = (projectId: string, name: string) => `${projectId}/${name}`;

  const agents: WorkspaceAdapter['agents'] = (projectId) => {
    const { renamed, removed } = changes();

    return base
      .agents(projectId)
      .filter((a) => !removed.includes(key(projectId, a.name)))
      .map((a) => ({ ...a, name: renamed[key(projectId, a.name)] ?? a.name }));
  };

  /** The seed's name for an agent shown as `name`. */
  const original = (projectId: string, name: string) =>
    Object.entries(changes().renamed)
      .find(([k, v]) => v === name && k.startsWith(`${projectId}/`))?.[0]
      .slice(projectId.length + 1) ?? name;

  return {
    workspace: {
      ...base,
      agents,
      subscribe(listener) {
        listeners.add(listener);
        const stop = base.subscribe(listener);

        return () => {
          listeners.delete(listener);
          stop();
        };
      },
    },
    admin: {
      idOf: (projectId, name) => agentId(original(projectId, name)),
      rename(projectId, from, to) {
        const name = to.trim();

        if (name === '') return 'Give it a name.';

        if (name !== from && agents(projectId).some((a) => a.name === name))
          return `${name} is taken in this project.`;

        const current = changes();
        save({
          ...current,
          renamed: { ...current.renamed, [key(projectId, original(projectId, from))]: name },
        });

        return null;
      },
      remove(projectId, name) {
        const current = changes();
        save({
          ...current,
          removed: [...current.removed, key(projectId, original(projectId, name))],
        });
      },
    },
  };
}
