import type { LocalStore } from './local-store.ts';

/** What the owner sets per project: how its agents work, commit and ask. */
export type ProjectSettings = {
  description: string;
  repoPath: string;
  defaultBranch: string;
  /** The agent that takes the owner's prompts in the project's Chat. */
  orchestrator: string;
  /** The engine new agents start on (claude-code, codex, …). */
  defaultEngine: string;
  /** How many agents may work at once. */
  maxWorking: string;
  autoApprovePlans: boolean;
  approveDeploys: boolean;
  approveMerges: boolean;
  approvePermissions: boolean;
  /** Commits carry an Agent-used trailer naming the agent. */
  agentTrailer: boolean;
  branchPrefix: string;
  /** Nix packages in the project's shell (the Terminal and the agents'). */
  nixPackages: string;
  /** Machine ids the agents may not use; the rest are open to them. */
  blockedMachines: string[];
  notify: 'everything' | 'approvals' | 'nothing';
  /** Per agent changes from its team defaults, by agent name. */
  agents: Record<string, AgentOverride>;
};

/** What the owner changed about one agent in this project. */
export type AgentOverride = {
  engine?: string;
  model?: string;
  machine?: string;
  paused?: boolean;
  autoApprove?: boolean;
};

export type ProjectSettingsAdapter = {
  get(projectId: string): ProjectSettings;
  set<K extends keyof ProjectSettings>(projectId: string, key: K, value: ProjectSettings[K]): void;
  subscribe(listener: () => void): () => void;
};

const KEY = 'dune.project-settings';

const defaults = (projectId: string): ProjectSettings => ({
  description: '',
  repoPath: `/work/${projectId}`,
  defaultBranch: 'master',
  orchestrator: 'Pearl',
  defaultEngine: 'claude-code',
  maxWorking: '6',
  autoApprovePlans: false,
  approveDeploys: true,
  approveMerges: true,
  approvePermissions: true,
  agentTrailer: true,
  branchPrefix: 'agent/',
  nixPackages: 'git ripgrep fd jq',
  blockedMachines: [],
  notify: 'approvals',
  agents: {},
});

/** Settings kept in the browser until the daemon has `project.settings.*`. */
export function localProjectSettings(store: LocalStore): ProjectSettingsAdapter {
  const listeners = new Set<() => void>();
  const all = () => store.get<Record<string, Partial<ProjectSettings>>>(KEY) ?? {};

  return {
    get: (projectId) => ({ ...defaults(projectId), ...all()[projectId] }),
    set(projectId, key, value) {
      const current = all();
      store.set(KEY, { ...current, [projectId]: { ...current[projectId], [key]: value } });

      for (const listener of listeners) listener();
    },
    subscribe(listener) {
      listeners.add(listener);

      return () => listeners.delete(listener);
    },
  };
}
