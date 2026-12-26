import type { LocalStore } from './local-store.ts';

export type GitAdapter = {
  /** The project's branches, the default first as git lists them. */
  branches(projectId: string): string[];
  /** Makes `name` from `from`; refuses a name git would refuse or one that exists. */
  create(projectId: string, name: string, from: string): string | null;
  subscribe(listener: () => void): () => void;
};

const KEY = 'dune.git-branches';
const SEED = ['master', 'develop', 'release/1.4', 'agent/tony/wa-login', 'agent/pearl/docs-pass'];

/** A ref name git accepts (`git check-ref-format --branch`, roughly). */
export const branchError = (name: string, existing: string[]): string | null => {
  if (name.trim() === '') return 'Name the branch.';

  if (
    !/^[\w./-]+$/.test(name) ||
    name.includes('..') ||
    name.startsWith('/') ||
    name.endsWith('/') ||
    name.endsWith('.lock')
  )
    return 'Letters, digits and . _ / - only, without ".." or a slash at either end.';

  return existing.includes(name) ? 'That branch already exists.' : null;
};

/** The project's branches, in the browser until the daemon runs `git branch`. */
export function localGit(store: LocalStore): GitAdapter {
  const listeners = new Set<() => void>();
  const added = () => store.get<Record<string, string[]>>(KEY) ?? {};

  return {
    branches: (projectId) => [...SEED, ...(added()[projectId] ?? [])],
    create(projectId, name, _from) {
      const error = branchError(name, this.branches(projectId));

      if (error) return error;

      const all = added();
      store.set(KEY, { ...all, [projectId]: [...(all[projectId] ?? []), name] });

      for (const listener of listeners) listener();

      return null;
    },
    subscribe(listener) {
      listeners.add(listener);

      return () => listeners.delete(listener);
    },
  };
}
