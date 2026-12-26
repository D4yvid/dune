<script lang="ts">
import { onMount, type Snippet } from 'svelte';
import { viewportDebug } from './debug.svelte.ts';
import { attachFocusRing } from './focus-ring.js';
import ViewportDebug from './ViewportDebug.svelte';
import { mountInstallTracker } from './install.svelte.js';
import { mountKeyboardTracker } from './keyboard.svelte.js';
import { attachSelectionGuard } from './selection-guard.js';
import { syncThemeColor } from './theme-color.js';
import { mountWcoTracker } from './wco.svelte.js';
import { attachZoomGuard } from './zoom-guard.js';

let { children }: { children?: Snippet } = $props();

onMount(() => {
  const root = document.documentElement;
  root.setAttribute('data-pwa-root', '');
  syncThemeColor();

  const cleanups = [
    attachFocusRing(),
    attachSelectionGuard(),
    attachZoomGuard(),
    mountKeyboardTracker(),
    mountWcoTracker(),
    mountInstallTracker(),
  ];

  return () => {
    for (const cleanup of cleanups) cleanup();
    root.removeAttribute('data-pwa-root');
  };
});
</script>

<div aria-hidden="true" data-pwa-top-strip=""></div>

{@render children?.()}

{#if viewportDebug.on}<ViewportDebug />{/if}
