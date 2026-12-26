<script lang="ts">
import type { IconName } from '../icons/paths.ts';
import type { PresetState } from '../onboarding/presets.ts';
import Icon from './Icon.svelte';

let {
  name,
  description,
  icon,
  state,
  onclick,
}: {
  name: string;
  description: string;
  icon: IconName;
  state: PresetState;
  onclick: () => void;
} = $props();

const pressed = $derived(state === 'mixed' ? 'mixed' : state === 'on');
</script>

<button type="button" class="tile" data-state={state} aria-pressed={pressed} {onclick}>
  <span class="glyph"><Icon name={icon} size="large" /></span>
  <span class="text">
    <span class="name">{name}</span>
    <span class="desc">{description}</span>
  </span>
</button>

<style>
  .tile {
    display: flex;
    align-items: center;
    gap: var(--space-5);
    padding: var(--space-4) var(--space-5);
    border: 1px solid var(--bg3);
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

  .glyph {
    display: flex;
    flex: none;
    color: var(--grey);
  }

  .tile[data-state='on'] .glyph,
  .tile[data-state='mixed'] .glyph {
    color: var(--purple);
  }

  .text {
    display: grid;
    min-width: 0;
  }

  .desc {
    overflow: hidden;
    color: var(--grey);
    font-size: var(--text-small);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* Compact on a phone: the name alone, in a smaller tile. */
  @media (max-width: 640px) {
    .tile {
      gap: var(--space-3);
      padding: var(--space-3);
      font-size: var(--text-small);
    }

    .desc {
      display: none;
    }
  }
</style>
