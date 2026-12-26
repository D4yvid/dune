import { workspace } from '../../adapters/index.ts';
import type { SettingsCategory } from '../../components/SettingsTree.svelte';

/** A project's settings as a tree; each category opens on a page that lists its own pages. */
export function projectSettingsTree(projectId: string, orchestrator: string): SettingsCategory[] {
  const base = `/p/${projectId}/settings`;
  const agents = workspace
    .agents(projectId)
    .toSorted((a, b) => Number(b.name === orchestrator) - Number(a.name === orchestrator));

  return [
    {
      title: 'Project',
      icon: 'box',
      href: `${base}/project`,
      pages: [
        {
          href: `${base}/general`,
          title: 'General',
          icon: 'box',
          description: 'Description, repository and default branch.',
        },
        {
          href: `${base}/git`,
          title: 'Git',
          icon: 'git-branch',
          description: 'Branch prefix and worktrees.',
        },
      ],
    },
    {
      title: 'Tools & languages',
      icon: 'tools',
      href: `${base}/tools`,
      pages: [
        {
          href: `${base}/tools/languages`,
          title: 'Languages',
          icon: 'code',
          description: 'Toolchains the agents build with.',
        },
        {
          href: `${base}/tools/tools`,
          title: 'Tools',
          icon: 'tools',
          description: 'Everyday development tools.',
        },
        {
          href: `${base}/tools/libraries`,
          title: 'Libraries',
          icon: 'archive',
          description: 'System-wide libraries: Python, Node.js, Ruby…',
        },
        {
          href: `${base}/tools/packages`,
          title: 'Packages',
          icon: 'box',
          description: 'Any package in nixpkgs.',
        },
      ],
    },
    {
      title: 'Agents',
      icon: 'robot',
      href: `${base}/agents`,
      pages: [
        {
          href: `${base}/agents/defaults`,
          title: 'Defaults',
          icon: 'robot',
          description: 'The orchestrator, the engine and how many work at once.',
        },
        ...agents.map((a) => ({
          href: `${base}/agents/${encodeURIComponent(a.name)}`,
          title: a.name === orchestrator ? `${a.name} · orchestrator` : a.name,
          icon: 'user' as const,
          picture: a.picture,
          description: `${a.role} · ${a.engine} · ${a.model}`,
        })),
      ],
    },
    {
      title: 'Machines',
      icon: 'server',
      href: `${base}/machines`,
      pages: workspace.machines().map((m) => ({
        href: `${base}/machines/${m.id}`,
        title: m.name,
        icon: m.kind === 'ssh' ? ('terminal' as const) : ('server' as const),
        tone: m.online ? 'var(--green)' : 'var(--grey-dim)',
        description: `${m.kind === 'ssh' ? 'SSH' : 'node'} · ${m.online ? 'online' : 'offline'}`,
      })),
      add: {
        href: `${base}/machines/new`,
        title: 'Add machine',
        icon: 'server',
        description: 'Join a node or reach one over SSH.',
      },
    },
    {
      title: 'Approvals',
      icon: 'check',
      href: `${base}/approvals`,
      pages: [
        {
          href: `${base}/approvals/rules`,
          title: 'What needs me',
          icon: 'check',
          description: 'Deploys, merges and permissions.',
        },
        {
          href: `${base}/notifications`,
          title: 'Notifications',
          icon: 'inbox',
          description: 'What reaches your phone and this browser.',
        },
      ],
    },
  ];
}
