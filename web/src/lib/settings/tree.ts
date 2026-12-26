import { machineSettings, setup, workspace } from '../adapters/index.ts';
import type { SettingsCategory } from '../components/SettingsTree.svelte';
import { pickerAgents } from '../home/agents.ts';

/** The app's settings as a tree; each category opens on a page that lists its own pages. */
export function appSettingsTree(): SettingsCategory[] {
  return [
    {
      title: 'General',
      icon: 'settings-cog',
      href: '/settings/general',
      pages: [
        {
          href: '/settings/account',
          title: 'Account',
          icon: 'user',
          description: 'This device and signing out.',
        },
        {
          href: '/settings/appearance',
          title: 'Appearance',
          icon: 'sliders',
          description: 'Theme.',
        },
        {
          href: '/settings/about',
          title: 'About',
          icon: 'info-box',
          description: 'Version and build.',
        },
      ],
    },
    {
      title: 'Agents',
      icon: 'robot',
      href: '/settings/agents',
      pages: [
        {
          href: '/settings/agents/default',
          title: 'Default engine',
          icon: 'robot',
          description: 'What the orchestrator runs on.',
        },
        ...pickerAgents(setup.state().installed).map((e) => ({
          href: `/settings/agents/${e.id}`,
          title: e.name,
          icon: 'cpu' as const,
        })),
      ],
    },
    {
      title: 'Tools & languages',
      icon: 'tools',
      href: '/settings/tools',
      pages: [
        {
          href: '/settings/tools/languages',
          title: 'Languages',
          icon: 'code',
          description: 'Toolchains the agents can build with.',
        },
      ],
    },
    {
      title: 'Machines',
      icon: 'server',
      href: '/settings/machines',
      pages: workspace.machines().map((m) => ({
        href: `/settings/machines/${m.id}`,
        title: machineSettings.get(m.id).name ?? m.name,
        icon: m.kind === 'ssh' ? ('terminal' as const) : ('server' as const),
        tone: m.online ? 'var(--green)' : 'var(--grey-dim)',
      })),
      add: { href: '/settings/machines/new', title: 'Add machine', icon: 'server' },
    },
  ];
}
