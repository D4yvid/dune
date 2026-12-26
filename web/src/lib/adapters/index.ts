import { type AgentSessionsAdapter, localAgentSessions } from './agent-sessions.ts';
import { type AuthAdapter, deviceName, liveAuth, localAuth } from './auth.ts';
import { browserStorage, localStore } from './local-store.ts';
import { type ConversationsAdapter, localConversations } from './conversations.ts';
import { type AppearanceAdapter, localAppearance } from './appearance.ts';
import { type AgentAdminAdapter, withAgentChanges } from './agent-changes.ts';
import { type AgentNotesAdapter, localAgentNotes } from './agent-notes.ts';
import { localMachineJoin, type MachineJoinAdapter } from './machine-join.ts';
import { localMachineSettings, type MachineSettingsAdapter } from './machine-settings.ts';
import { type GitAdapter, localGit } from './git.ts';
import { type HostFilesAdapter, localHostFiles } from './host-files.ts';
import { localNixPackages, type NixPackagesAdapter } from './nix-packages.ts';
import { localProjectSettings, type ProjectSettingsAdapter } from './project-settings.ts';
import { localSetup, type SetupAdapter } from './setup.ts';
import { localSourceFiles, type SourceFilesAdapter } from './source-files.ts';
import { localWorkItems, type WorkItemsAdapter } from './work-items.ts';
import { localWorkspace, type WorkspaceAdapter } from './workspace.ts';

/**
 * `local` (the default for now) runs the whole UI in the browser, with data
 * in local storage, so the frontend is built before its features are wired
 * to the daemon. `live` talks to the daemon: VITE_DUNE_ADAPTER=live.
 */
const mode = import.meta.env.VITE_DUNE_ADAPTER ?? 'local';
const store = localStore(browserStorage());
const device = deviceName(typeof navigator === 'undefined' ? '' : navigator.userAgent);

export const auth: AuthAdapter =
  mode === 'live'
    ? liveAuth((input, init) => fetch(input, init), device, store)
    : localAuth(store, device);

/** Onboarding choices and installs; local until the daemon has `engine.*` and `tool.*`. */
export const setup: SetupAdapter = localSetup(store);

/** Projects, teams, channels, inbox and machines: the v9 scenario, local until the daemon is wired. */
const roster = withAgentChanges(localWorkspace(store), store);

export const workspace: WorkspaceAdapter = roster.workspace;

/** Renaming and removing agents: local until the daemon has `agent.rename` and `agent.remove`. */
export const agentAdmin: AgentAdminAdapter = roster.admin;

/** Conversations without a project (Home): local in both modes until the daemon has them. */
export const conversations: ConversationsAdapter = localConversations(store);

/** Per-project settings: local until the daemon has them. */
export const projectSettings: ProjectSettingsAdapter = localProjectSettings(store);

/** The project's files: local until the daemon serves the checkout. */
export const sourceFiles: SourceFilesAdapter = localSourceFiles();

/** The project's work items: local until the daemon's `work_item.*` is wired. */
export const workItems: WorkItemsAdapter = localWorkItems(store);

/** The agents' live sessions; in the browser until the daemon streams them. */
export const agentSessions: AgentSessionsAdapter = localAgentSessions(store);

/** The devbox's files, for the file picker: local until the daemon serves them. */
export const hostFiles: HostFilesAdapter = localHostFiles();

/** The project's git branches: local until the daemon runs git. */
export const git: GitAdapter = localGit(store);

/** A slice of nixpkgs: local until the daemon searches the real one. */
export const nixPackages: NixPackagesAdapter = localNixPackages();

/** Agents' memories and instructions: local until the daemon has them. */
export const agentNotes: AgentNotesAdapter = localAgentNotes(store);

/** The app's look on this device: theme and font. */
export const appearance: AppearanceAdapter = localAppearance(store);

/** Per-machine settings and use history: local until the daemon has them. */
export const machineSettings: MachineSettingsAdapter = localMachineSettings(store);

/** Joining a node or adding an SSH target: simulated until the daemon has `machine.join.*`. */
export const machineJoin: MachineJoinAdapter = localMachineJoin();
