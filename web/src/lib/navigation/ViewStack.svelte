<script lang="ts">
import { type Snippet } from 'svelte';
import { drag } from './drag.js';
import { axisTransition, type MotionAxis, reducedMotion } from './motion.js';
import { backSlide, hasNativeBack } from './platform.js';
import {
  applyPredictiveBackFrame,
  computePredictiveBack,
  settlePredictiveBack,
} from './predictive-back.js';
import ViewLevel from './ViewLevel.svelte';

export type ViewPanel = {
  id: string;
  axis?: MotionAxis;
  content?: Snippet;
};

let {
  base,
  panels,
  renderPanel,
  onPop,
  backGesture = 'auto',
  split = false,
}: {
  base: Snippet;
  panels: ViewPanel[];
  renderPanel?: Snippet<[ViewPanel]>;
  onPop: () => void;
  backGesture?: 'auto' | 'always' | 'never';
  /**
   * Wide screens: the base and the panels sit side by side, nothing is
   * covered and nothing animates. Switching it keeps every level mounted.
   */
  split?: boolean;
} = $props();

const openers: Array<HTMLElement | null> = [];
let depth = 0;
let stackEl = $state<HTMLElement | null>(null);
let swipedOut = false;

$effect.pre(() => {
  const count = panels.length;
  while (depth < count) {
    openers[depth++] =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;
  }
  while (depth > count) {
    const opener = openers[--depth];
    queueMicrotask(() => opener?.isConnected && opener.focus({ preventScroll: true }));
  }
});

const gestureEnabled = $derived(
  !split && (backGesture === 'always' || (backGesture === 'auto' && !hasNativeBack())),
);

/** Escape in a text field belongs to the field, not to the stack. */
const editable = (target: EventTarget | null) =>
  target instanceof HTMLElement &&
  (target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName));

function enterPanel(node: Element) {
  if (split || backSlide.slidByBrowser()) return { duration: 0 };

  if (reducedMotion()) {
    return { duration: 120, css: (t: number) => `opacity: ${t}` };
  }

  return axisTransition(node, { axis: 'x' });
}

function exitPanel(node: Element) {
  const skip = split || swipedOut || backSlide.slidByBrowser();
  swipedOut = false;

  if (skip) return { duration: 0 };

  if (reducedMotion()) {
    return { duration: 120, css: (t: number) => `opacity: ${t}` };
  }

  return axisTransition(node, { axis: 'x' });
}

function topDragAttachment() {
  let topEl: HTMLElement | null = null;
  let belowEl: HTMLElement | null = null;
  // Only the page leaving and the one it uncovers take part; the rest of the stack hides meanwhile.
  let hidden: HTMLElement[] = [];
  const restore = () => {
    for (const el of hidden) el.style.visibility = '';
    hidden = [];
  };

  let width = 1;
  let height = 1;
  let settling = false;

  return drag({
    axis: 'x',
    edge: 24,
    disabled: () => !gestureEnabled || panels.length === 0 || settling,
    accepts: (dir) => dir === 1,
    start: () => {
      if (!stackEl) return;

      const panelEls = stackEl.querySelectorAll<HTMLElement>('[data-view-panel]');
      topEl = panelEls[panelEls.length - 1] ?? null;
      belowEl =
        panelEls.length > 1
          ? (panelEls[panelEls.length - 2] ?? null)
          : stackEl.querySelector<HTMLElement>(':scope > [data-view-level]');

      hidden = [...stackEl.children].filter(
        (el): el is HTMLElement => el instanceof HTMLElement && el !== topEl && el !== belowEl,
      );

      for (const el of hidden) el.style.visibility = 'hidden';

      width = Math.max(1, stackEl.clientWidth);
      height = Math.max(1, stackEl.clientHeight);
    },
    move: ({ dx, clientY }) => {
      if (!topEl) return;

      applyPredictiveBackFrame(topEl, belowEl, computePredictiveBack(dx, width, clientY, height));
    },
    end: ({ dx, clientY, velocity, cancelled }) => {
      const el = topEl;
      const under = belowEl;
      topEl = null;
      belowEl = null;

      const frame = computePredictiveBack(dx, width, clientY, height);
      const shouldPop = !cancelled && (frame.raw > 0.35 || velocity > 0.45);

      if (!el) {
        restore();

        if (shouldPop) {
          swipedOut = true;
          onPop();
        }

        return;
      }

      settling = true;
      void settlePredictiveBack(el, under, frame, shouldPop).finally(() => {
        restore();

        if (shouldPop) {
          swipedOut = true;
          onPop();
        }

        settling = false;
      });
    },
  });
}

$effect(() => {
  if (typeof window === 'undefined') return;

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== 'Escape' || split || panels.length === 0 || editable(event.target)) return;

    event.preventDefault();
    backSlide.ownBack();
    onPop();
  };

  window.addEventListener('keydown', onKeyDown);

  return () => window.removeEventListener('keydown', onKeyDown);
});
</script>

<div
  bind:this={stackEl}
  {@attach topDragAttachment()}
 class={["view-stack", { split }]}
>
  <ViewLevel covered={!split && panels.length > 0}>
    {@render base()}
  </ViewLevel>

  {#each panels as panel, index (panel.id)}
    <div
      data-view-panel=""
      in:enterPanel
      out:exitPanel
      class="view-panel"
    >
      <ViewLevel covered={!split && index + 1 < panels.length}>
        {#if panel.content}
          {@render panel.content()}
        {:else if renderPanel}
          {@render renderPanel(panel)}
        {/if}
      </ViewLevel>
    </div>
  {/each}
</div>

<style>
  .view-stack {
    position: relative;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: var(--bg-dim);
  }

  .view-panel {
    position: absolute;
    inset: 0;
    background: var(--bg0);
  }

  /* Side by side: the base takes --split-base-w, the top panel the rest. */
  .view-stack.split {
    display: grid;
    grid-template-columns: var(--split-base-w, auto) minmax(0, 1fr);
  }

  .view-stack.split > :global([data-view-level]) {
    position: relative;
    inset: auto;
  }

  .view-stack.split > .view-panel {
    position: relative;
    inset: auto;
    grid-row: 1;
    grid-column: 2;
  }
</style>
