<script lang="ts">
import type { Snippet } from 'svelte';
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

const panels = $derived(pushed ? [{ id: 'center', axis: 'x' as const }] : []);
</script>

{#snippet base()}
  <div class="base">
    {@render rail()}
    <aside class="side">{@render sidebar()}</aside>
  </div>
{/snippet}

{#snippet center()}
  <main class="center">{@render children()}</main>
{/snippet}

{#if narrow}
  <div class="phone">
    <ViewStack {base} {panels} onPop={onback}>
      {#snippet renderPanel()}
        {@render center()}
      {/snippet}
    </ViewStack>
  </div>
{:else}
  <div class="desk">
    {@render base()}
    {@render center()}
  </div>
{/if}

<style>
  .desk,
  .phone {
    height: 100dvh;
    overflow: hidden;
  }

  /* Wide: rail, sidebar and center side by side (the base box dissolves into the grid). */
  .desk {
    display: grid;
    grid-template-columns: var(--rail-w) var(--side-w) minmax(0, 1fr);
  }

  .desk > .base {
    display: contents;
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
