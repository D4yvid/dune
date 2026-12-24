<script lang="ts">
import type { PresetState } from '../onboarding/presets.ts';

let {
  name,
  count,
  state,
  onclick,
}: { name: string; count: number; state: PresetState; onclick: () => void } = $props();

const pressed = $derived(state === 'mixed' ? 'mixed' : state === 'on');
</script>

<button type="button" class="tile" data-state={state} aria-pressed={pressed} {onclick}>
  <span class="name">{name}</span>
  <span class="count">{count} items</span>
</button>

<style>
  .tile {
    display: grid;
    gap: var(--space-1);
    padding: var(--space-4) var(--space-5);
    border: 1px solid var(--bg3);
    border-left: var(--accent-w) solid var(--bg3);
    background: var(--bg0);
    color: var(--fg);
    font-family: inherit;
    font-size: var(--text);
    text-align: left;
    cursor: pointer;
  }

  .tile:hover {
    background: var(--bg1);
  }

  .tile[data-state='on'] {
    border-left-color: var(--purple);
    background: var(--bg-purple);
    color: var(--fg-bright);
  }

  .tile[data-state='mixed'] {
    border-left-color: var(--purple);
  }

  .count {
    color: var(--grey);
    font-size: var(--text-small);
  }
</style>
