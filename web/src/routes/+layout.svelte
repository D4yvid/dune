<script lang="ts">
import '#lib/styles/tokens.css';
import '#lib/styles/base.css';
import '#lib/styles/pwa-base.css';
import '#lib/styles/touch-targets.css';
import { onMount, type Snippet } from 'svelte';
import { PwaRoot } from '#lib/pwa/index.ts';
import { installOverlayScrollbars } from '#lib/shell/overlay-scrollbars.ts';
import { installTokenCopy } from '#lib/shell/token-copy.ts';

let { children }: { children: Snippet } = $props();

onMount(() => {
  const stopScrollbars = installOverlayScrollbars();
  const stopCopy = installTokenCopy();

  return () => {
    stopScrollbars?.();
    stopCopy();
  };
});
</script>

<PwaRoot>
  {@render children()}
</PwaRoot>
