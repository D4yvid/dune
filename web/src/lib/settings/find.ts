import type { SettingsCategory, SettingsPage } from '../components/SettingsTree.svelte';

/** What sits at a settings path: a page in its category, or the category's own page (no `page`). */
export function settingsAt(
  tree: SettingsCategory[],
  href: string,
): { category: SettingsCategory; page?: SettingsPage } | null {
  for (const category of tree) {
    if (category.href === href) return { category };

    const page = [...category.pages, ...(category.add ? [category.add] : [])].find(
      (p) => p.href === href,
    );

    if (page) return { category, page };
  }

  return null;
}
