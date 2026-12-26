<script lang="ts">
import type { Snippet } from 'svelte';
import type { IconName } from '../icons/paths.ts';
import Icon from './Icon.svelte';
import type { TextSize } from './text-size.ts';

let {
  size = 'default',
  icon,
  iconColor,
  active = false,
  sub = false,
  last = false,
  dim = false,
  expanded,
  href,
  onclick,
  title,
  badge,
  lead,
  children,
}: {
  size?: TextSize;
  icon?: IconName;
  /** A palette token for the icon alone (a file's language). */
  iconColor?: string;
  active?: boolean;
  sub?: boolean;
  /** The last sub row under its parent: the tree guide ends here. */
  last?: boolean;
  dim?: boolean;
  /** For a button that opens a group (a folder): whether it is open. */
  expanded?: boolean;
  href?: string;
  onclick?: () => void;
  title?: string;
  badge?: Snippet;
  /** Drawn in the icon's place: an agent's picture. */
  lead?: Snippet;
  children: Snippet;
} = $props();

const current = $derived(active ? 'page' : undefined);
</script>

{#snippet body()}
  {#if sub}<span class="tree-branch" data-last={last} aria-hidden="true"></span>{/if}
  {#if lead}<span class="icon-box">{@render lead()}</span>
  {:else if icon}<span class="icon-box" style:color={iconColor}><Icon name={icon} /></span>{/if}
  <span class="label">{@render children()}</span>
  {#if badge}<span class="badge">{@render badge()}</span>{/if}
{/snippet}

{#if href}
  <a class={["item", { sub, dim }]} {href} {title} aria-current={current} data-text={size}>{@render body()}</a>
{:else}
  <button type="button" class={["item", { sub, dim }]} {onclick} {title} aria-current={current} aria-expanded={expanded} data-text={size}>
    {@render body()}
  </button>
{/if}

<style>
  .icon-box {
    display: flex;
    flex: none;
  }

  .item {
    font-size: var(--size);
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    width: 100%;
    height: var(--item-height);
    padding: 0 var(--space-6);
    border: 0;
    background: none;
    color: var(--grey);
    font-family: inherit;
    text-align: left;
    text-decoration: none;
    cursor: pointer;
  }

  .item:hover {
    background: var(--bg1);
    color: var(--fg);
  }

  .item[aria-current='page'] {
    background: var(--bg-purple);
    color: var(--fg-bright);
  }

  .dim {
    color: var(--grey-dim);
  }

  .label {
    min-width: 0;
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .badge {
    margin-left: auto;
    flex: none;
  }
</style>
