<script lang="ts">
import { type Snippet, tick } from 'svelte';
import Icon from '../components/Icon.svelte';
import { providePaneBack } from '../components/pane-back.ts';
import { backSlide } from '../navigation/platform.js';
import type { Level } from '../navigation/route-stack.svelte.ts';
import ViewStack, { type ViewPanel } from '../navigation/ViewStack.svelte';

let {
  narrow,
  pushed,
  onback,
  rail,
  sidebar,
  aside,
  asideTitle = 'Details',
  ondrawer = () => {},
  levels = [],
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
  /** The side column's name, on top of its page on phones. */
  asideTitle?: string;
  ondrawer?: (open: boolean) => void;
  /** Phones: the stack of pushed pages; only the top one is live. */
  levels?: Level[];
  children: Snippet;
} = $props();

// One tree for both widths: wide screens show the center beside the sidebar
// (split), phones stack it on top. Crossing the breakpoint keeps it mounted.
const panels = $derived.by(() => {
  if (!narrow) return [{ id: 'center', axis: 'x' as const }];

  if (!pushed) return [];

  return levels.length > 0
    ? levels.map((l) => ({ id: l.id, axis: 'x' as const }))
    : [{ id: 'center', axis: 'x' as const }];
});
const levelOf = (id: string) => levels.find((l) => l.id === id);
/** The top page level is live; so is the side column when it is open right on top of it. */
const livePage = $derived(
  narrow && pushed ? (levels.filter((l) => !l.aside).at(-1)?.id ?? 'center') : 'center',
);
const liveAside = $derived(levels.at(-1)?.aside ? levels.at(-1)?.id : undefined);
const stillOf = (id: string) => levels.find((l) => l.id === id)?.still ?? null;

/** A level below the top shows the still copy of its page. */
const showStill = (still: Node | null) => (node: HTMLElement) => {
  if (still) node.replaceChildren(still);
};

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
  get drawer() {
    return narrow && aside !== undefined;
  },
  openDrawer: () => ondrawer(true),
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
  <ViewStack {base} {panels} split={!narrow} onPop={() => (narrow && liveAside ? ondrawer(false) : onback())}>
    {#snippet renderPanel(panel: ViewPanel)}
      {#if panel.id === liveAside && aside}
        <div class="aside-page" data-live="aside">
          <header class="aside-head">
            <button type="button" class="aside-back" aria-label="Back" onclick={() => { backSlide.ownBack(); ondrawer(false); }}><Icon name="chevron-left" /></button>
            <span class="aside-title">{asideTitle}</span>
          </header>
          <div class="aside-body">{@render aside()}</div>
        </div>
      {:else if levelOf(panel.id)?.aside || panel.id !== livePage}
        <div class="panel still" {@attach showStill(stillOf(panel.id))}></div>
      {:else}
      <div class={['panel', { 'with-aside': aside && !narrow }]}>
        <main class="center" tabindex="-1" data-live="page" bind:this={center}>{@render children()}</main>
        {#if aside && !narrow}
          <aside class="right" aria-label="Team and machines">{@render aside()}</aside>
        {/if}
      </div>
      {/if}
    {/snippet}
  </ViewStack>
</div>

<style>
  .shell {
    --split-base-w: calc(var(--rail-w) + var(--side-w));

    /* Fixed to the whole screen: in an installed iOS app 100dvh stops short of the safe areas. */
    position: fixed;
    top: 0;
    right: 0;
    left: 0;
    height: var(--pwa-app-h, 100%);
    /* Every level, pushed ones included, starts below the status bar; nothing draws under it. */
    padding-top: var(--pwa-safe-top, 0px);
    overflow: hidden;
    background: var(--bg-dim);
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
    isolation: isolate;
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

  .aside-page {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--bg-dim);
  }

  .aside-head {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--icon-gap);
    height: var(--head-h);
    padding: 0 var(--space-6) 0 var(--space-3);
    border-bottom: 1px solid var(--bg3);
  }

  .aside-back {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--fg-bright);
  }

  .aside-title {
    color: var(--fg-bright);
    font-weight: 700;
  }

  .aside-body {
    flex: 1;
    min-height: 0;
    overflow-x: hidden;
    overflow-y: auto;
  }

  .still {
    pointer-events: none;
  }

  .panel.with-aside {
    grid-template-columns: minmax(0, 1fr) var(--right-w);
  }

  .right {
    min-height: 0;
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
