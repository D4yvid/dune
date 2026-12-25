<script lang="ts">
import type { Snippet } from 'svelte';
import type { IconName } from '../icons/paths.ts';
import Icon from './Icon.svelte';

let {
  icon,
  iconColor,
  title,
  meta,
  leading,
  trailing,
}: {
  icon: IconName;
  /** A palette token for the icon alone. */
  iconColor?: string;
  title: string;
  meta?: string;
  /** Before the icon: a back button. */
  leading?: Snippet;
  trailing?: Snippet;
} = $props();
</script>

<!-- The v9 pane header: icon, title, a dim meta line, then actions on the right. -->
<div class="head">
  {#if leading}{@render leading()}{/if}
  <span class="icon-box" style:color={iconColor}><Icon name={icon} /></span>
  <h1 class="title">{title}</h1>
  {#if meta}<span class="meta">{meta}</span>{/if}
  {#if trailing}<span class="trailing">{@render trailing()}</span>{/if}
</div>

<style>
  .icon-box {
    display: flex;
    flex: none;
  }

  .head {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--icon-gap);
    height: var(--head-h);
    padding: 0 var(--space-7);
    border-bottom: 1px solid var(--bg3);
    background: var(--bg-dim);
    color: var(--grey);
  }

  .title {
    overflow: hidden;
    color: var(--fg-bright);
    font-size: inherit;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* The icon sits 4px from the title; the meta keeps 8px. */
  .meta {
    margin-left: var(--space-2);
    overflow: hidden;
    font-size: var(--text-small);
    white-space: nowrap;
  }

  .trailing {
    display: flex;
    align-items: center;
    margin-left: auto;
  }
</style>
