<script lang="ts">
import type { Snippet } from 'svelte';

/**
 * The root every screen sits in: exactly the screen, whatever its shape. It is pinned to the whole
 * screen (an installed iOS app's real height, from --pwa-app-h, where 100% falls short), starts
 * below the status bar and never scrolls itself; its child fills what is left and scrolls inside.
 * The bottom safe area is left to the screen's own bottom bar, which pads for it.
 */
let { children, class: extra }: { children: Snippet; class?: string } = $props();
</script>

<div class={['base-shell', extra]}>{@render children()}</div>

<style>
  .base-shell {
    position: fixed;
    top: 0;
    right: 0;
    left: 0;
    display: flex;
    flex-direction: column;
    height: var(--pwa-app-h, 100%);
    padding-top: var(--pwa-safe-top, 0px);
    overflow: hidden;
    background: var(--bg-dim);
  }

  .base-shell > :global(*) {
    flex: 1;
    min-height: 0;
  }
</style>
