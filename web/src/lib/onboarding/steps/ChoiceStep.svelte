<script lang="ts">
import OptionRow from '../../components/OptionRow.svelte';
import PresetTile from '../../components/PresetTile.svelte';
import type { CatalogItem, Preset } from '../catalog.ts';
import { presetState, togglePreset } from '../presets.ts';

let {
  items,
  presets,
  selected,
  onchange,
}: {
  items: CatalogItem[];
  presets: Preset[];
  selected: string[];
  onchange: (selected: string[]) => void;
} = $props();

const chosen = $derived(new Set(selected));

function preset(id: string) {
  onchange([...togglePreset(chosen, presets, id)]);
}

function toggle(id: string, on: boolean) {
  const next = new Set(chosen);

  if (on) next.add(id);
  else next.delete(id);

  onchange([...next]);
}
</script>

<section class="presets" aria-label="Presets">
  {#each presets as p (p.id)}
    <PresetTile name={p.name} description={p.description} icon={p.icon} state={presetState(chosen, p)} onclick={() => preset(p.id)} />
  {/each}
</section>

<div class="list">
  {#each items as item (item.id)}
    <OptionRow
      name={item.name}
      description={item.description}
      logo={item.logo}
      checked={chosen.has(item.id)}
      onchange={(on) => toggle(item.id, on)}
    />
  {/each}
</div>

<style>
  /* Six presets in a 3×2 grid; one column on narrow screens. */
  .presets {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--space-4);
    margin-bottom: var(--space-7);
  }

  @media (max-width: 640px) {
    .presets {
      grid-template-columns: 1fr;
    }
  }

  .list {
    display: grid;
    gap: var(--space-2);
  }
</style>
