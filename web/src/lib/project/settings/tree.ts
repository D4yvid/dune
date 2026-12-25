import { workspace } from '../../adapters/index.ts';
import type { SettingsCategory, SettingsPage } from '../../components/SettingsTree.svelte';

/** A project's settings as a tree: Project, Agents, Machines, Approvals, each with its pages. */
export function projectSettingsTree(projectId: string, orchestrator: string): SettingsCategory[] {
  const base = `/p/${projectId}/settings`;
  const agents = workspace
    .agents(projectId)
    .toSorted((a, b) => Number(b.name === orchestrator) - Number(a.name === orchestrator));

  return [
    {
      title: 'Project',
      icon: 'box',
      pages: [
        { href: `${base}/general`, title: 'General', icon: 'box' },
        { href: `${base}/git`, title: 'Git', icon: 'git-branch' },
        { href: `${base}/environment`, title: 'Environment', icon: 'terminal' },
      ],
    },
    {
      title: 'Agents',
      icon: 'robot',
      pages: [
        { href: `${base}/agents`, title: 'Defaults', icon: 'robot' },
        ...agents.map((a) => ({
          href: `${base}/agents/${encodeURIComponent(a.name)}`,
          title: a.name === orchestrator ? `${a.name} · orchestrator` : a.name,
          icon: 'user' as const,
        })),
      ],
    },
    {
      title: 'Machines',
      icon: 'server',
      pages: workspace
        .machines()
        .map((m) => ({ href: `${base}/machines/${m.id}`, title: m.name, icon: 'server' as const })),
      add: { href: `${base}/machines/new`, title: 'Add machine', icon: 'server' },
    },
    {
      title: 'Approvals',
      icon: 'check',
      pages: [
        { href: `${base}/approvals`, title: 'Approvals', icon: 'check' },
        { href: `${base}/notifications`, title: 'Notifications', icon: 'inbox' },
      ],
    },
  ];
}

/** The page at a settings path, with the category it sits in. */
export function settingsPageAt(
  tree: SettingsCategory[],
  href: string,
): { category: SettingsCategory; page: SettingsPage } | null {
  for (const category of tree) {
    const page = [...category.pages, ...(category.add ? [category.add] : [])].find(
      (p) => p.href === href,
    );

    if (page) return { category, page };
  }

  return null;
}
