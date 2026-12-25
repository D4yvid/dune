import { setup, workspace } from '../adapters/index.ts';
import type { SettingsCategory } from '../components/SettingsTree.svelte';
import { pickerAgents } from '../home/agents.ts';

/** The app's settings as a tree: General, Agents, Tools, Machines, each with its pages. */
export function appSettingsTree(): SettingsCategory[] {
  return [
    {
      title: 'General',
      icon: 'settings-cog',
      pages: [
        { href: '/settings/account', title: 'Account', icon: 'user' },
        { href: '/settings/appearance', title: 'Appearance', icon: 'sliders' },
        { href: '/settings/about', title: 'About', icon: 'info-box' },
      ],
    },
    {
      title: 'Agents',
      icon: 'robot',
      pages: [
        { href: '/settings/agents', title: 'Default engine', icon: 'robot' },
        ...pickerAgents(setup.state().installed).map((e) => ({
          href: `/settings/agents/${e.id}`,
          title: e.name,
          icon: 'cpu' as const,
        })),
      ],
    },
    {
      title: 'Tools',
      icon: 'tools',
      pages: [{ href: '/settings/tools', title: 'Tools & languages', icon: 'tools' }],
    },
    {
      title: 'Machines',
      icon: 'server',
      pages: workspace.machines().map((m) => ({
        href: `/settings/machines/${m.id}`,
        title: m.name,
        icon: 'server' as const,
      })),
      add: { href: '/settings/machines/new', title: 'Add machine', icon: 'server' },
    },
  ];
}
