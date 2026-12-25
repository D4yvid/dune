<script lang="ts">
import type { Snippet } from 'svelte';
import type { IconName } from '../icons/paths.ts';
import Icon from './Icon.svelte';
import { paneBack } from './pane-back.ts';

let {
  icon,
  iconColor,
  title,
  meta,
  leading,
  trailing,
  face,
}: {
  icon: IconName;
  /** A palette token for the icon alone. */
  iconColor?: string;
  title: string;
  meta?: string;
  /** Before the icon: a back button. */
  leading?: Snippet;
  trailing?: Snippet;
  /** In place of the icon: a picture (an agent's face on its session). */
  face?: Snippet;
} = $props();

const back = paneBack();
</script>

<!-- The v9 pane header: icon, title, a dim meta line, then actions on the right. -->
<div class="head">
  {#if back?.show}
    <button type="button" class="pane-back" aria-label="Back" onclick={back.back}><Icon name="chevron-left" /></button>
  {:else if leading}{@render leading()}{/if}
  <span class="icon-box" style:color={iconColor}>{#if face}{@render face()}{:else}<Icon name={icon} />{/if}</span>
  <h1 class="title">{title}</h1>
  {#if meta}<span class="meta">{meta}</span>{/if}
  {#if trailing}<span class="trailing">{@render trailing()}</span>{/if}
  {#if back?.drawer}
    <button type="button" class="pane-menu" aria-label="Open the side panel" onclick={back.openDrawer}><Icon name="menu" /></button>
  {/if}
</div>

<style>
  /* A phone's back, in the header's own row: a 44px target flush with the left edge. */
  .pane-back {
    display: grid;
    flex: none;
    place-items: center;
    width: 44px;
    height: 44px;
    margin-left: calc(-1 * var(--space-4));
    padding: 0;
    border: 0;
    background: none;
    color: var(--fg-bright);
    cursor: pointer;
  }

  .pane-menu {
    display: grid;
    flex: none;
    place-items: center;
    width: 44px;
    height: 44px;
    margin-left: auto;
    margin-right: calc(-1 * var(--space-4));
    padding: 0;
    border: 0;
    background: none;
    color: var(--fg-bright);
    cursor: pointer;
  }

  .trailing + .pane-menu {
    margin-left: 0;
  }

  .pane-menu:active,
  .pane-back:active {
    background: var(--bg1);
  }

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
