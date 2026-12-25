import type { IconName } from '../icons/paths.ts';
import type { Agent } from '../proto/Agent.ts';
import type { InboxItem } from '../proto/InboxItem.ts';
import type { Machine } from '../proto/Machine.ts';
import type { Message } from '../proto/Message.ts';
import type { MessagePart } from '../proto/MessagePart.ts';
import type { Project } from '../proto/Project.ts';
import type { Team } from '../proto/Team.ts';
import type { Thread } from '../proto/Thread.ts';
import type { LocalStore } from './local-store.ts';
import type { StateMachine } from './state-machines.ts';
import { clubAgents, clubMessages, clubTeams, clubThreads } from './workspace-seed.ts';
import { chatMessages, chatThreads } from './workspace-seed-chat.ts';
import { parseMachines } from './machine-format.ts';
import { clubMachineDocs } from './state-machines-seed.ts';
import { clubFiles, clubWorktrees } from './workspace-seed-code.ts';
import { docHistory, withSnapshots } from './workspace-seed-history.ts';
import {
  clubDocs,
  clubSkills,
  clubSymbols,
  clubViews,
  seedLimits,
} from './workspace-seed-extras.ts';
import {
  moreAgents,
  moreMessages,
  moreTeams,
  moreThreads,
  projectList,
  seedInbox,
  seedMachines,
} from './workspace-seed-more.ts';

/* Frontend-only types until dune-proto has docs, views, skills and symbols. */

/** `approval` is the id of the message holding the doc's approval part. */
export type DocEntry = {
  id: string;
  projectId: string;
  title: string;
  icon: IconName;
  markdown: string;
  approval: string | null;
  /** The folder the agent filed it in, as a path ('specs/auth'); null for a loose doc. */
  folder: string | null;
  /** A doc with a fixed format and its own view: the log book is a timeline. */
  kind?: 'logbook' | 'machine';
};
/** An agent engine's subscription use: the rolling 5-hour window and the week. */
export type AgentLimit = {
  engine: string;
  session: { pct: number; resetsAt: number };
  week: { pct: number; resetsAt: number };
};
/** An option the view's agent offers, shown beside the view to change how it behaves. */
export type ViewOption =
  | { id: string; label: string; kind: 'toggle'; value: boolean }
  | { id: string; label: string; kind: 'select'; choices: string[]; value: string };
export type ViewEntry = {
  id: string;
  projectId: string;
  title: string;
  icon: IconName;
  html: string;
  options: ViewOption[];
};
/** A commit that touched a doc; `agent` and `engine` come from its Agent-used trailer. */
export type DocCommit = {
  sha: string;
  message: string;
  agent: string;
  engine: string;
  at: number;
  added: number;
  removed: number;
  /** The doc as this commit left it. */
  markdown: string;
};
/** A file or, with children, a folder of the project's checkout. */
export type FileNode = { name: string; path: string; children?: FileNode[] };
export type { StateMachine } from './state-machines.ts';
/** A git worktree and the agent working in it, if any. */
export type Worktree = {
  id: string;
  projectId: string;
  branch: string;
  path: string;
  agent: string | null;
  machine: string | null;
};
export type Skill = { name: string; scope: 'global' | 'project'; description: string };
export type SymbolKind =
  | 'module'
  | 'class'
  | 'struct'
  | 'interface'
  | 'enum'
  | 'function'
  | 'method'
  | 'field'
  | 'constant';
/** A symbol in the code; a member's name is `Owner.member`. */
export type CodeSymbol = {
  name: string;
  kind: SymbolKind;
  /** How it reads in code: `start(phone: String): Boolean`. */
  signature?: string;
  /** The package or namespace that reaches it (`club.tools.adb`), for symbols outside a container. */
  namespace?: string;
  file: string;
  line: number;
};

export type WorkspaceAdapter = {
  projects(): Project[];
  project(id: string): Project | null;
  teams(projectId: string): Team[];
  agents(projectId: string): Agent[];
  /** Channels (parent null) first, then their threads. */
  threads(projectId: string): Thread[];
  closedCount(threadId: string): number;
  messages(threadId: string): Message[];
  /** Open items for the owner, newest first: one project's, or every project's. */
  inbox(projectId?: string): InboxItem[];
  machines(): Machine[];
  limits(): AgentLimit[];
  files(projectId: string): FileNode[];
  /** The doc's commits, newest first. */
  docHistory(docId: string): DocCommit[];
  worktrees(projectId: string): Worktree[];
  stateMachines(projectId: string): StateMachine[];
  /** A view's options with the owner's changes applied. */
  viewOptions(viewId: string): ViewOption[];
  setViewOption(viewId: string, optionId: string, value: boolean | string): void;
  docs(projectId: string): DocEntry[];
  views(projectId: string): ViewEntry[];
  skills(projectId: string): Skill[];
  symbols(projectId: string): CodeSymbol[];
  approvalState(messageId: string): 'pending' | 'approved';
  post(threadId: string, parts: MessagePart[]): Message;
  /** Approves the message's approval and clears the inbox items that point at it. */
  approve(messageId: string): void;
  subscribe(listener: () => void): () => void;
};

const KEY = 'workspace';
const CLOSED: Record<string, number> = { 'club-agents': 14 };

/** What changes over the seed: owner messages and approvals. */
type Changes = {
  posted: Message[];
  approved: string[];
  viewOptions: Record<string, Record<string, boolean | string>>;
};

const teams = [...clubTeams, ...moreTeams];
const agents = [...clubAgents, ...moreAgents];
/** The Chat first, then channels, then their threads. */
const rank = (thread: Thread) => {
  if (thread.kind === 'direct') return 0;

  return thread.parent === null ? 1 : 2;
};

const threads = [...chatThreads, ...clubThreads, ...moreThreads];
const seedMessages = [...chatMessages, ...clubMessages, ...moreMessages];

const byProject = <T extends { projectId: string }>(items: T[], projectId: string) =>
  items.filter((item) => item.projectId === projectId);

export function localWorkspace(
  store: LocalStore,
  options: { now?: () => number } = {},
): WorkspaceAdapter {
  const now = options.now ?? Date.now;
  const listeners = new Set<() => void>();

  const changes = (): Changes => ({
    posted: [],
    approved: [],
    viewOptions: {},
    ...store.get<Partial<Changes>>(KEY),
  });

  const save = (next: Changes) => {
    store.set(KEY, next);
    for (const listener of listeners) listener();
  };

  const inbox = (projectId?: string) => {
    const approved = new Set(changes().approved);

    return seedInbox
      .filter((item) => !approved.has(item.message_id))
      .filter((item) => projectId === undefined || item.project_id === projectId)
      .sort((a, b) => b.created_at - a.created_at);
  };

  const project = (id: string): Project | null => {
    const found = projectList.find((p) => p.id === id);

    if (!found) return null;

    const teamIds = new Set(teams.filter((t) => t.project_id === id).map((t) => t.id));

    return {
      id: found.id,
      name: found.name,
      icon: null,
      pending_for_owner: inbox(id).length,
      agents_working: agents.filter((a) => teamIds.has(a.team_id) && a.status === 'working').length,
    };
  };

  return {
    projects: () => projectList.flatMap((p) => project(p.id) ?? []),
    project,
    teams: (projectId) => teams.filter((t) => t.project_id === projectId),
    agents(projectId) {
      const teamIds = new Set(teams.filter((t) => t.project_id === projectId).map((t) => t.id));

      return agents.filter((a) => teamIds.has(a.team_id));
    },
    threads: (projectId) =>
      threads.filter((t) => t.project_id === projectId).sort((a, b) => rank(a) - rank(b)),
    closedCount: (threadId) => CLOSED[threadId] ?? 0,
    messages: (threadId) =>
      [...seedMessages, ...changes().posted]
        .filter((m) => m.thread_id === threadId)
        .sort((a, b) => a.at - b.at),
    inbox,
    machines: () => seedMachines,
    limits: () => seedLimits(now()),
    files: (projectId) => (projectId === 'club-device' ? clubFiles : []),
    docHistory(docId) {
      const doc = clubDocs.find((d) => d.id === docId);

      return withSnapshots(docHistory[docId] ?? [], doc?.markdown ?? '');
    },
    worktrees: (projectId) => clubWorktrees.filter((w) => w.projectId === projectId),
    stateMachines: (projectId) =>
      parseMachines(
        byProject(clubMachineDocs, projectId).map((d) => ({
          markdown: d.markdown,
          meta: { id: d.id.replace(/^machine-/, ''), projectId, docId: d.id },
        })),
      ),
    viewOptions(viewId) {
      const changed = changes().viewOptions[viewId] ?? {};
      const view = clubViews.find((v) => v.id === viewId);

      return (view?.options ?? []).map((o) => {
        const value = changed[o.id];

        if (o.kind === 'toggle') return typeof value === 'boolean' ? { ...o, value } : o;

        return typeof value === 'string' ? { ...o, value } : o;
      });
    },
    setViewOption(viewId, optionId, value) {
      const current = changes();
      const view = { ...current.viewOptions[viewId], [optionId]: value };
      save({ ...current, viewOptions: { ...current.viewOptions, [viewId]: view } });
    },
    docs: (projectId) => byProject([...clubDocs, ...clubMachineDocs], projectId),
    views: (projectId) => byProject(clubViews, projectId),
    skills: (projectId) => (projectId === 'club-device' ? clubSkills : []),
    symbols: (projectId) => (projectId === 'club-device' ? clubSymbols : []),
    approvalState: (messageId) => (changes().approved.includes(messageId) ? 'approved' : 'pending'),
    post(threadId, parts) {
      const posted: Message = {
        id: crypto.randomUUID(),
        thread_id: threadId,
        author: 'owner',
        at: now(),
        parts,
        seen_by: [],
      };

      const current = changes();
      save({ ...current, posted: [...current.posted, posted] });

      return posted;
    },
    approve(messageId) {
      const current = changes();

      if (current.approved.includes(messageId)) return;

      save({ ...current, approved: [...current.approved, messageId] });
    },
    subscribe(listener) {
      listeners.add(listener);

      return () => listeners.delete(listener);
    },
  };
}
