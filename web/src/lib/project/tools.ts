import type { IconName } from '../icons/paths.ts';

export type Tool = { id: string; label: string; icon: IconName };

/** Code intelligence and code viewing. */
export const CODEBASE: Tool[] = [
  { id: 'source', label: 'Source code', icon: 'code' },
  { id: 'worktrees', label: 'Worktrees', icon: 'git-branch' },
  { id: 'work-items', label: 'Work items', icon: 'git-pull-request' },
  { id: 'symbols', label: 'Symbols', icon: 'circuit-board' },
  { id: 'state-machines', label: 'State machines', icon: 'algorithm' },
  { id: 'terminal', label: 'Terminal', icon: 'terminal' },
];

/** What the project's agents can use. */
export const PROJECT: Tool[] = [
  { id: 'skills', label: 'Skills', icon: 'wand' },
  { id: 'mcp', label: 'MCP servers', icon: 'cloud' },
  { id: 'machines', label: 'Machines', icon: 'server' },
];

export const toolById = (id: string): Tool | undefined =>
  [...CODEBASE, ...PROJECT].find((t) => t.id === id);
