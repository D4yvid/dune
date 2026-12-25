<script lang="ts">
import '#lib/styles/tokens.css';
import '#lib/styles/base.css';
import '#lib/styles/pwa-base.css';
import '#lib/styles/touch-targets.css';
import { onMount, type Snippet } from 'svelte';
import { PwaRoot } from '#lib/pwa/index.ts';
import { installOverlayScrollbars } from '#lib/shell/overlay-scrollbars.ts';
import ContextMenuHost from '#lib/shell/ContextMenuHost.svelte';
import TooltipHost from '#lib/shell/TooltipHost.svelte';
import { installEdgeGuard } from '#lib/shell/edge-guard.ts';
import { installTokenCopy } from '#lib/shell/token-copy.ts';

let { children }: { children: Snippet } = $props();

onMount(() => {
  const stopScrollbars = installOverlayScrollbars();
  const stopCopy = installTokenCopy();
  const stopEdge = installEdgeGuard();

  return () => {
    stopScrollbars?.();
    stopCopy();
    stopEdge();
  };
});
</script>

<PwaRoot>
  {@render children()}
  <ContextMenuHost />
  <TooltipHost />
</PwaRoot>
