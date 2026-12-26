<script lang="ts">
import '#lib/styles/tokens.css';
import '#lib/styles/base.css';
import '@fontsource/inter/400.css';
import '@fontsource/inter/700.css';
import '@fontsource/jetbrains-mono/400.css';
import '@fontsource/jetbrains-mono/700.css';
import '@fontsource/opendyslexic/400.css';
import '@fontsource/opendyslexic/700.css';
import '#lib/styles/fonts.css';
import '#lib/styles/pwa-base.css';
import '#lib/styles/touch-targets.css';
import { onMount, type Snippet } from 'svelte';
import { appearance } from '#lib/adapters/index.ts';
import { PwaRoot } from '#lib/pwa/index.ts';
import { installOverlayScrollbars } from '#lib/shell/overlay-scrollbars.ts';
import ContextMenuHost from '#lib/shell/ContextMenuHost.svelte';
import TooltipHost from '#lib/shell/TooltipHost.svelte';
import { installEdgeGuard } from '#lib/shell/edge-guard.ts';
import { installTokenCopy } from '#lib/shell/token-copy.ts';

let { children }: { children: Snippet } = $props();

onMount(() => {
  // The app is up: the loading shell from app.html fades out and goes.
  const boot = document.getElementById('dune-boot');
  boot?.classList.add('gone');
  setTimeout(() => boot?.remove(), 200);
  const stopScrollbars = installOverlayScrollbars();
  const stopCopy = installTokenCopy();
  const stopEdge = installEdgeGuard();
  // The chosen font, on the root, so every token that names a face follows it.
  const showFont = () => {
    document.documentElement.dataset.font = appearance.get().font;
  };

  showFont();
  const stopFont = appearance.subscribe(showFont);

  return () => {
    stopScrollbars?.();
    stopCopy();
    stopEdge();
    stopFont();
  };
});
</script>

<PwaRoot>
  {@render children()}
  <ContextMenuHost />
  <TooltipHost />
</PwaRoot>
