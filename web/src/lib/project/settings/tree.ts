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
          description: 'Name, description and repository.',
        },
        {
          href: `${base}/git`,
          title: 'Git',
          icon: 'git-branch',
          description: 'Branches and commit trailers.',
        },
      ],
    },
    {
      title: 'Tools & languages',
      icon: 'tools',
      href: `${base}/tools`,
      pages: [
        {
          href: `${base}/nix`,
          title: 'Nix environment',
          icon: 'terminal',
          description: 'Packages in the Terminal and every agent shell.',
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
        icon: 'server' as const,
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
          description: 'Plans, deploys, merges and permissions.',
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
