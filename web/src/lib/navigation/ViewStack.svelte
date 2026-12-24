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
}: {
  base: Snippet;
  panels: ViewPanel[];
  renderPanel?: Snippet<[ViewPanel]>;
  onPop: () => void;
  backGesture?: 'auto' | 'always' | 'never';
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
  backGesture === 'always' || (backGesture === 'auto' && !hasNativeBack()),
);

function enterPanel(node: Element) {
  if (backSlide.slidByBrowser()) return { duration: 0 };

  if (reducedMotion()) {
    return { duration: 120, css: (t: number) => `opacity: ${t}` };
  }

  return axisTransition(node, { axis: 'x' });
}

function exitPanel(node: Element) {
  const skip = swipedOut || backSlide.slidByBrowser();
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
        if (shouldPop) {
          swipedOut = true;
          onPop();
        }

        return;
      }

      settling = true;
      void settlePredictiveBack(el, under, frame, shouldPop).finally(() => {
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
    if (event.key !== 'Escape' || panels.length === 0) return;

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
 class="view-stack"
>
  <ViewLevel covered={panels.length > 0}>
    {@render base()}
  </ViewLevel>

  {#each panels as panel, index (panel.id)}
    <div
      data-view-panel=""
      in:enterPanel
      out:exitPanel
      class="view-panel"
    >
      <ViewLevel covered={index + 1 < panels.length}>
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
    border-left: 1px solid var(--bg3);
  }
</style>
