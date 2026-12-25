<script lang="ts">
import { type Snippet, tick } from 'svelte';
import ViewStack from '../navigation/ViewStack.svelte';

let {
  narrow,
  pushed,
  onback,
  rail,
  sidebar,
  children,
}: {
  narrow: boolean;
  /** The route is a level above the sidebar (phones push it on top). */
  pushed: boolean;
  onback: () => void;
  rail: Snippet;
  sidebar: Snippet;
  children: Snippet;
} = $props();

// One tree for both widths: wide screens show the center beside the sidebar
// (split), phones stack it on top. Crossing the breakpoint keeps it mounted.
const panels = $derived(pushed || !narrow ? [{ id: 'center', axis: 'x' as const }] : []);

let center = $state<HTMLElement | null>(null);

// A pushed level covers the opener (inert), so focus would fall to <body>:
// move it into the new level for keyboards and screen readers.
$effect(() => {
  if (!(narrow && pushed)) return;

  void tick().then(() => center?.focus({ preventScroll: true }));
});
</script>

{#snippet base()}
  <div class="base">
    {@render rail()}
    <!-- On a phone's first level the sidebar is the page's main content. -->
    <aside class="side" role={narrow && !pushed ? 'main' : undefined}>{@render sidebar()}</aside>
  </div>
{/snippet}

<div class="shell">
  <ViewStack {base} {panels} split={!narrow} onPop={onback}>
    {#snippet renderPanel()}
      <main class="center" tabindex="-1" bind:this={center}>{@render children()}</main>
    {/snippet}
  </ViewStack>
</div>

<style>
  .shell {
    --split-base-w: calc(var(--rail-w) + var(--side-w));

    height: 100dvh;
    overflow: hidden;
  }

  .base {
    display: grid;
    grid-template-columns: var(--rail-w) minmax(0, 1fr);
    height: 100%;
    min-height: 0;
  }

  .side {
    display: flex;
    flex-direction: column;
    min-height: 0;
    padding-top: var(--pwa-safe-top, 0px);
    overflow-y: auto;
    border-right: 1px solid var(--bg3);
    background: var(--bg-dim);
  }

  .center:focus {
    outline: none;
  }

  .center {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
    background: var(--bg0);
  }
</style>
