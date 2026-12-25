<script lang="ts">
import type { Snippet } from 'svelte';
import Icon from './Icon.svelte';

/** A side-panel section whose heading folds it away (Team, Limits, Machines…). */
let {
  title,
  open = $bindable(true),
  children,
}: { title: string; open?: boolean; children: Snippet } = $props();

const id = $props.id();
</script>

<section class="panel-section" aria-label={title}>
  <h2 class="heading">
    <button type="button" class="toggle" aria-expanded={open} aria-controls="{id}-body" onclick={() => (open = !open)}>
      <span class="title">{title.toUpperCase()}</span>
      <span class="fold" data-open={open}><Icon name="chevron-down" /></span>
    </button>
  </h2>
  {#if open}<div id="{id}-body">{@render children()}</div>{/if}
</section>

<style>
  .heading {
    margin: 0;
    font: inherit;
  }

  .toggle {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    width: 100%;
    padding: var(--space-4) var(--space-6) var(--space-2);
    border: 0;
    background: none;
    color: var(--fg);
    font: inherit;
    font-weight: 700;
    letter-spacing: 0.05em;
    text-align: left;
    cursor: pointer;
  }

  .toggle:hover {
    color: var(--fg-bright);
  }

  .title {
    flex: 1;
  }

</style>
