<script lang="ts">
import { tick } from 'svelte';
import type { MenuAction } from '../components/context-actions.ts';
import Icon from '../components/Icon.svelte';
import { menuGroups, restore, type Snapshot, snapshot } from './menu-actions.ts';

/**
 * The app's own right click menu, in place of the browser's, on screens with a mouse. It opens at
 * the pointer (or under the focused element for the menu key) with what fits what was clicked. A
 * right click inside any menu does nothing; one a component's own menu takes is left to it.
 */
let open = $state<{ x: number; y: number; groups: MenuAction[][]; snap: Snapshot } | null>(null);
let active = $state(-1);
let el = $state<HTMLElement | null>(null);
let place = $state({ left: 0, top: 0 });

const items = $derived(open ? open.groups.flat() : []);
const indexOf = (action: MenuAction) => items.indexOf(action);

function close(refocus = false) {
  if (open && refocus) restore(open.snap);

  open = null;
}

async function show(event: MouseEvent, target: Element) {
  const keyboard = event.button !== 2 && event.clientX === 0 && event.clientY === 0;
  const rect = target.getBoundingClientRect();
  const snap = snapshot(target);

  open = {
    x: keyboard ? rect.left : event.clientX,
    y: keyboard ? rect.bottom : event.clientY,
    groups: menuGroups(snap),
    snap,
  };

  active = -1;
  place = { left: open.x, top: open.y };
  await tick();

  if (!el || !open) return;

  const { width, height } = el.getBoundingClientRect();

  place = {
    left: Math.max(4, Math.min(open.x, innerWidth - width - 4)),
    top: open.y + height > innerHeight - 4 ? Math.max(4, open.y - height) : open.y,
  };

  el.focus({ preventScroll: true });
}

function onContextMenu(event: MouseEvent) {
  if (!matchMedia('(hover: hover)').matches || !(event.target instanceof Element)) return;

  if (event.target.closest('[data-menu-content]')) {
    event.preventDefault();

    return;
  }

  if (event.defaultPrevented) return;

  event.preventDefault();
  void show(event, event.target);
}

function run(action: MenuAction) {
  if (action.disabled) return;

  close();
  action.run();
}

/** The next enabled entry from `from`, stepping by `step`, wrapping around. */
function step(from: number, by: number): number {
  for (let n = 1; n <= items.length; n++) {
    const i = (from + by * n + items.length * n) % items.length;

    if (!items[i]?.disabled) return i;
  }

  return -1;
}

function onKeyDown(event: KeyboardEvent) {
  const moves: Record<string, () => number> = {
    ArrowDown: () => step(active, 1),
    ArrowUp: () => step(active < 0 ? 0 : active, -1),
    Home: () => step(-1, 1),
    End: () => step(0, -1),
  };

  const move = moves[event.key];

  if (move) active = move();
  else if (event.key === 'Enter' || event.key === ' ') {
    const action = items[active];

    if (action) run(action);
  } else if (event.key === 'Escape' || event.key === 'Tab') close(true);
  else return;

  event.preventDefault();
  event.stopPropagation();
}

$effect(() => {
  const outside = (event: Event) => {
    if (open && !(event.target instanceof Node && el?.contains(event.target))) close();
  };

  const dismiss = () => close();

  window.addEventListener('contextmenu', onContextMenu);
  window.addEventListener('pointerdown', outside, true);
  window.addEventListener('scroll', outside, true);
  window.addEventListener('resize', dismiss);
  window.addEventListener('blur', dismiss);

  return () => {
    window.removeEventListener('contextmenu', onContextMenu);
    window.removeEventListener('pointerdown', outside, true);
    window.removeEventListener('scroll', outside, true);
    window.removeEventListener('resize', dismiss);
    window.removeEventListener('blur', dismiss);
  };
});
</script>

{#if open}
  <div
    bind:this={el}
    class="dune-menu app-menu"
    role="menu"
    tabindex="-1"
    data-menu-content=""
    style:left="{place.left}px"
    style:top="{place.top}px"
    onkeydown={onKeyDown}
  >
    {#each open.groups as group, g (g)}
      {#if g > 0}<div class="dune-menu-separator" role="separator"></div>{/if}
      {#each group as action (action)}
        <button
          type="button"
          role="menuitem"
          class="dune-menu-item"
          disabled={action.disabled}
          data-highlighted={indexOf(action) === active ? '' : undefined}
          onpointermove={() => (active = action.disabled ? -1 : indexOf(action))}
          onclick={() => run(action)}
        >
          {#if action.icon}<Icon name={action.icon} />{:else}<span class="no-icon"></span>{/if}
          <span class="label">{action.label}</span>
          {#if action.hint}<span class="hint">{action.hint}</span>{/if}
        </button>
      {/each}
    {/each}
  </div>
{/if}

<style>
  .app-menu {
    position: fixed;
    z-index: 60;
    max-width: 320px;
    outline: none;
  }

  .dune-menu-item {
    width: 100%;
    border: 0;
    background: none;
    font: inherit;
    text-align: left;
  }

  .dune-menu-item:disabled {
    color: var(--grey);
    cursor: default;
  }

  .no-icon {
    width: 24px;
  }

  .label {
    flex: 1;
  }

  .hint {
    padding-left: var(--space-6);
    color: var(--grey);
    font-size: var(--text-small);
  }
</style>
