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
  /** The branch the orchestrator works on; empty means the default branch. */
  orchestratorBranch: string;
  /** Deploys that wait for the owner, by environment. */
  approveDeploys: Record<DeployEnv, boolean>;
  /** Branches a merge into waits for the owner. */
  mergeBranches: string[];
  /** Kinds of new permission that wait for the owner (see PERMISSIONS). */
  permissions: string[];
  branchPrefix: string;
  /** Each agent works in a git worktree of its own. */
  isolatedWorktrees: boolean;
  /** Nix attributes in the project's shell (the Terminal and the agents'). */
  packages: string[];
  /** Machine ids the agents may not use; the rest are open to them. */
  blockedMachines: string[];
  notify: 'everything' | 'approvals' | 'nothing';
  /** Per agent changes from its team defaults, by agent name. */
  agents: Record<string, AgentOverride>;
};

export type DeployEnv = 'development' | 'staging' | 'production';

/** Kinds of permission an agent can ask for the first time. */
export const PERMISSIONS = [
  { id: 'tool', label: 'A tool it never used', description: 'A command or MCP tool new to it.' },
  { id: 'machine', label: 'A machine it never used', description: 'Running on another machine.' },
  {
    id: 'network',
    label: 'A new network host',
    description: 'Reaching a host outside the allow list.',
  },
  { id: 'secret', label: 'A secret', description: 'Reading a token, key or password.' },
  { id: 'package', label: 'A new package', description: 'Adding a Nix package to the shell.' },
  { id: 'sudo', label: 'Root on a machine', description: 'Anything run as root.' },
] as const;

/** What the owner changed about one agent in this project. */
export type AgentOverride = {
  engine?: string;
  model?: string;
  machine?: string;
  paused?: boolean;
  autoApprove?: boolean;
  /** How many steps it may take on one work item before it checks in. */
  maxSteps?: number;
  /** Reviews another agent's work before it merges. */
  reviews?: boolean;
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
  orchestratorBranch: '',
  approveDeploys: { development: false, staging: false, production: true },
  mergeBranches: ['master'],
  permissions: PERMISSIONS.map((p) => p.id),
  branchPrefix: 'agent/',
  isolatedWorktrees: true,
  packages: ['git', 'ripgrep', 'fd', 'jq'],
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
