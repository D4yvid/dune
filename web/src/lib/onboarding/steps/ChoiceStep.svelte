<script lang="ts">
import OptionRow from '../../components/OptionRow.svelte';
import SearchInput from '../../components/SearchInput.svelte';
import PresetTile from '../../components/PresetTile.svelte';
import type { CatalogItem, Preset } from '../catalog.ts';
import { presetState, togglePreset } from '../presets.ts';
import { jobOf, runJob } from '../../settings/installs.svelte.ts';

let {
  items,
  presets,
  noun,
  selected,
  onchange,
}: {
  /** What the items are, for the search label: "tools", "languages". */
  noun: string;
  items: CatalogItem[];
  presets: Preset[];
  selected: string[];
  onchange: (selected: string[]) => void;
} = $props();

const chosen = $derived(new Set(selected));
let query = $state('');
const shown = $derived.by(() => {
  const q = query.trim().toLowerCase();

  return q === ''
    ? items
    : items.filter((item) => `${item.name} ${item.description}`.toLowerCase().includes(q));
});

function preset(id: string) {
  const next = togglePreset(chosen, presets, id);

  for (const item of next) if (!chosen.has(item)) runJob(item, false);

  for (const item of chosen) if (!next.has(item)) runJob(item, true);

  onchange([...next]);
}

function toggle(id: string, on: boolean) {
  runJob(id, !on);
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

<div class="choice">
<div class="search">
  <SearchInput label="Search {noun}" bind:value={query} />
</div>

<div class="list">
  {#each shown as item (item.id)}
    <OptionRow
      name={item.name}
      description={item.description}
      logo={item.logo}
      checked={chosen.has(item.id)}
      progress={jobOf(item.id)}
      onchange={(on) => toggle(item.id, on)}
    />
  {:else}
    <p class="empty">No {noun} match "{query.trim()}".</p>
  {/each}
</div>
</div>

<style>
  /* Six presets in a 3×2 grid; 2×3 on narrow screens. */
  .presets {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--space-4);
    margin-bottom: var(--space-7);
  }

  /* Two columns of compact tiles on a phone, so the packages below keep room. */
  @media (max-width: 640px) {
    .presets {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: var(--space-3);
      margin-bottom: var(--space-5);
    }
  }

  /* Presets and search stay put; the list scrolls. */
  .choice {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  .search {
    margin-bottom: var(--space-4);
  }

  .list {
    display: grid;
    flex: 1;
    align-content: start;
    gap: var(--space-2);
    min-height: 0;
    overflow-y: auto;
  }

  .empty {
    padding: var(--space-5);
    color: var(--grey-dim);
  }
</style>
