<script lang="ts">
import type { Snippet } from 'svelte';

/** A settings page's scrolling body: its rows at most 800px wide, centred in the pane. */
let { children }: { children: Snippet } = $props();
</script>

<div class="body"><div class="rows">{@render children()}</div></div>

<style>
  .body {
    flex: 1;
    min-height: 0;
    padding: var(--space-6) var(--space-7) calc(2 * var(--space-7));
    overflow-x: hidden;
    overflow-y: auto;
  }

  .rows {
    display: grid;
    max-width: 800px;
    margin: 0 auto;
  }
</style>
