<script lang="ts">
import { tick } from 'svelte';

/**
 * The app's own tooltips, in place of the browser's. Anything with a `title` (or a
 * `data-tooltip`) shows its text in the app's style after a short rest, or at once with
 * `data-tooltip-instant`; `data-tooltip-side="right"` puts it beside instead of below. A title
 * moves into `data-tooltip` on first hover, so the browser never shows its own; an element named
 * only by its title keeps that name as its aria-label. Screens with a mouse only.
 */
const DELAY = 500;
const GAP = 6;

let tip = $state<{ text: string; anchor: HTMLElement } | null>(null);
let el = $state<HTMLElement | null>(null);
let place = $state({ left: -9999, top: -9999 });

/** The element under the pointer that has a tooltip, its title moved out of the browser's reach. */
function tooltipped(target: EventTarget | null): HTMLElement | null {
  if (!(target instanceof Element)) return null;

  const found = target.closest<HTMLElement>('[title], [data-tooltip]');

  if (!found) return null;

  const title = found.getAttribute('title');

  if (title !== null) {
    found.removeAttribute('title');

    if (title) found.dataset.tooltip = title;

    if (title && !found.hasAttribute('aria-label') && !found.textContent?.trim())
      found.setAttribute('aria-label', title);
  }

  // A chip in a project shows its preview card at this moment instead.
  if (found.dataset.token && 'chipPreviews' in document.body.dataset) return null;

  return found.dataset.tooltip ? found : null;
}

async function show(anchor: HTMLElement) {
  tip = { text: anchor.dataset.tooltip ?? '', anchor };
  place = { left: -9999, top: -9999 };
  await tick();

  if (!el || tip?.anchor !== anchor) return;

  const box = anchor.getBoundingClientRect();
  const { width, height } = el.getBoundingClientRect();
  const beside = anchor.dataset.tooltipSide === 'right';
  const left = beside ? box.right + GAP : box.left + (box.width - width) / 2;
  const below = box.bottom + GAP + height <= innerHeight;
  const top = beside
    ? box.top + (box.height - height) / 2
    : below
      ? box.bottom + GAP
      : box.top - GAP - height;

  place = {
    left: Math.round(Math.max(4, Math.min(left, innerWidth - width - 4))),
    top: Math.round(Math.max(4, top)),
  };
}

$effect(() => {
  if (!matchMedia('(hover: hover)').matches) return;

  let timer: ReturnType<typeof setTimeout> | undefined;
  let current: HTMLElement | null = null;
  const hide = () => {
    clearTimeout(timer);
    current = null;
    tip = null;
  };

  const onover = (event: PointerEvent) => {
    const anchor = tooltipped(event.target);

    if (anchor === current) return;

    hide();

    if (!anchor) return;

    current = anchor;
    timer = setTimeout(() => void show(anchor), 'tooltipInstant' in anchor.dataset ? 0 : DELAY);
  };

  // A popover or menu that opens takes over from the tooltip.
  const observer = new MutationObserver(() => {
    if (tip && document.querySelector('[data-popover-content], [data-menu-content]')) hide();
  });

  observer.observe(document.body, { childList: true, subtree: true });
  window.addEventListener('pointerover', onover);
  window.addEventListener('pointerdown', hide, true);
  window.addEventListener('scroll', hide, true);
  window.addEventListener('blur', hide);

  return () => {
    hide();
    observer.disconnect();
    window.removeEventListener('pointerover', onover);
    window.removeEventListener('pointerdown', hide, true);
    window.removeEventListener('scroll', hide, true);
    window.removeEventListener('blur', hide);
  };
});
</script>

{#if tip}
  <div bind:this={el} class="tooltip" role="tooltip" style:left="{place.left}px" style:top="{place.top}px">{tip.text}</div>
{/if}

<style>
  .tooltip {
    position: fixed;
    z-index: 70;
    max-width: 320px;
    padding: var(--space-1) var(--space-4);
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
    color: var(--fg-bright);
    font-size: var(--text-small);
    pointer-events: none;
    white-space: pre-line;
  }
</style>
