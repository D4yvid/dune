<script lang="ts">
import type { Snippet } from 'svelte';

/**
 * The root every screen sits in: exactly the viewport, whatever its shape (inset: 0, never a vh
 * unit, which iOS measures past the visible area in an installed app). It starts below the status
 * bar where the page draws under it, and never scrolls itself; its child fills the rest.
 * The bottom safe area is left to the screen's own bottom bar, which pads for it.
 */
let { children, class: extra }: { children: Snippet; class?: string } = $props();
</script>

<div class={['base-shell', extra]}>{@render children()}</div>

<style>
  .base-shell {
    position: fixed;
    inset: 0;
    display: flex;
    flex-direction: column;
    padding-top: var(--pwa-safe-top, 0px);
    overflow: hidden;
    background: var(--bg-dim);
  }

  .base-shell > :global(*) {
    flex: 1;
    min-height: 0;
  }
</style>
