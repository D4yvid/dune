<script lang="ts" module>
import type { IconName } from '../icons/paths.ts';

/** A page of settings in the tree. */
export type SettingsPage = {
  href: string;
  title: string;
  icon?: IconName;
  /** A palette token for the icon (a machine online or not). */
  tone?: string;
  /** An agent's picture, in the icon's place; null draws its identicon. */
  picture?: string | null;
  description?: string;
};
/** A category: its pages sit under it on the tree; `add` ends it with a way to make one more. */
export type SettingsCategory = {
  title: string;
  icon: IconName;
  /** The category's own page, listing its pages. */
  href: string;
  pages: SettingsPage[];
  add?: SettingsPage;
};
</script>

<script lang="ts">
import Avatar from './Avatar.svelte';
import Icon from './Icon.svelte';
import SidebarItem from './SidebarItem.svelte';

/** The settings' own sidebar: categories, each with its pages beneath on a tree guide. */
let {
  title,
  backHref,
  backLabel = 'Back',
  categories,
  activePath,
}: {
  title: string;
  /** Where leaving the settings goes. */
  backHref: string;
  backLabel?: string;
  categories: SettingsCategory[];
  activePath: string;
} = $props();

const rowsOf = (category: SettingsCategory) => (category.add ? [...category.pages, category.add] : category.pages);
</script>

<nav class="tree" aria-label={title}>
  <header class="head">
    <a class="back" href={backHref} aria-label={backLabel} title={backLabel}><Icon name="chevron-left" /></a>
    <span class="title">{title}</span>
  </header>
  {#each categories as category (category.title)}
    <div class="category">
      <SidebarItem icon={category.icon} href={category.href} active={activePath === category.href}>{category.title}</SidebarItem>
    </div>
    {#each rowsOf(category) as page, i (page.href)}
      {#snippet picture()}<Avatar name={page.title} src={page.picture ?? null} size={18} fit />{/snippet}
      <SidebarItem
        sub
        last={i === rowsOf(category).length - 1}
        dim={page === category.add}
        icon={page.icon}
        iconColor={page.tone}
        lead={page.picture === undefined ? undefined : picture}
        href={page.href}
        active={activePath === page.href}>{page === category.add ? `+ ${page.title}` : page.title}</SidebarItem
      >
    {/each}
  {/each}
</nav>

<style>
  .tree {
    display: grid;
    align-content: start;
    padding-bottom: var(--space-5);
  }

  .head {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    height: var(--head-h);
    margin-bottom: var(--space-3);
    padding: 0 var(--space-6) 0 var(--space-3);
    border-bottom: 1px solid var(--bg3);
  }

  /* Categories read brighter than the pages beneath them. */
  .category :global(a) {
    color: var(--fg-bright);
  }

  .back {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    color: var(--fg-bright);
  }

  .back:hover {
    background: var(--bg1);
  }

  .title {
    color: var(--fg-bright);
    font-weight: 700;
  }
</style>
