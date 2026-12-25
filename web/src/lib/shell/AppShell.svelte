<script lang="ts">
import { type Snippet, tick } from 'svelte';
import { providePaneBack } from '../components/pane-back.ts';
import { backSlide } from '../navigation/platform.js';
import ViewStack from '../navigation/ViewStack.svelte';

let {
  narrow,
  pushed,
  onback,
  rail,
  sidebar,
  aside,
  children,
}: {
  narrow: boolean;
  /** The route is a level above the sidebar (phones push it on top). */
  pushed: boolean;
  onback: () => void;
  rail: Snippet;
  sidebar: Snippet;
  /** A right column beside the center on wide screens (Team and Machines); phones give it a route. */
  aside?: Snippet;
  children: Snippet;
} = $props();

// One tree for both widths: wide screens show the center beside the sidebar
// (split), phones stack it on top. Crossing the breakpoint keeps it mounted.
const panels = $derived(pushed || !narrow ? [{ id: 'center', axis: 'x' as const }] : []);

let center = $state<HTMLElement | null>(null);

// The page's own header carries the phone's back button, merged into it as one bar.
providePaneBack({
  get show() {
    return narrow && pushed;
  },
  back() {
    backSlide.ownBack();
    onback();
  },
});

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
      <div class={['panel', { 'with-aside': aside && !narrow }]}>
        <main class="center" tabindex="-1" bind:this={center}>{@render children()}</main>
        {#if aside && !narrow}
          <aside class="right" aria-label="Team and machines">{@render aside()}</aside>
        {/if}
      </div>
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
    /* Never sideways: a long row ellipsizes instead of scrolling the sidebar. */
    overflow-x: hidden;
    overflow-y: auto;
    border-right: 1px solid var(--bg3);
    background: var(--bg-dim);
  }

  .panel {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    height: 100%;
    min-height: 0;
  }

  .panel.with-aside {
    grid-template-columns: minmax(0, 1fr) var(--right-w);
  }

  .right {
    min-height: 0;
    padding-top: var(--pwa-safe-top, 0px);
    overflow-x: hidden;
    overflow-y: auto;
    border-left: 1px solid var(--bg3);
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
