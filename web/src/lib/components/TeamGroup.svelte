<script lang="ts">
import type { Snippet } from 'svelte';
import type { IconName } from '../icons/paths.ts';
import Icon from './Icon.svelte';

let {
  name,
  icon,
  count,
  open = $bindable(true),
  children,
}: { name: string; icon: IconName; count: number; open?: boolean; children: Snippet } = $props();

const id = $props.id();
</script>

<section class="group">
  <button type="button" class="head" aria-expanded={open} aria-controls="{id}-members" onclick={() => (open = !open)}>
    <span class="chevron" data-open={open}><Icon name="chevron-down" /></span>
    <Icon name={icon} />
    <span class="name">{name}</span>
    <span class="count">{count}</span>
  </button>
  {#if open}
    <div id="{id}-members">{@render children()}</div>
  {/if}
</section>

<style>
  .head {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    width: 100%;
    padding: var(--space-3) var(--space-6);
    border: 0;
    background: transparent;
    color: var(--grey);
    font: inherit;
    font-size: var(--text-small);
    text-align: left;
    cursor: pointer;
  }

  .head:hover {
    color: var(--fg-bright);
  }

  .name {
    color: var(--fg);
    font-weight: bold;
  }

  .count {
    margin-left: auto;
  }

  /* A quarter turn, snapped: no tween through in-between angles. */
  .chevron {
    display: flex;
    transform: rotate(-90deg);
  }

  .chevron[data-open='true'] {
    transform: none;
  }
</style>
