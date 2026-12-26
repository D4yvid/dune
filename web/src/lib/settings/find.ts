import type { SettingsCategory, SettingsPage } from '../components/SettingsTree.svelte';

/** What sits at a settings path: a page in its category, or the category's own page (no `page`). */
export function settingsAt(
  tree: SettingsCategory[],
  href: string,
): { category: SettingsCategory; page?: SettingsPage; sub?: string } | null {
  for (const category of tree) {
    if (category.href === href) return { category };

    const page = [...category.pages, ...(category.add ? [category.add] : [])].find(
      (p) => p.href === href,
    );

    if (page) return { category, page };
  }

  // A page's own subpage (an agent's memory): its page, and the rest of the path.
  const slash = href.lastIndexOf('/');
  const parent = slash > 0 ? settingsAt(tree, href.slice(0, slash)) : null;

  return parent?.page && !parent.sub ? { ...parent, sub: href.slice(slash + 1) } : null;
}
