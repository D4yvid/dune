<script lang="ts">
import AgentCard from '../../components/AgentCard.svelte';
import type { CatalogItem } from '../catalog.ts';
import type { Install } from './install.ts';

let {
  items,
  installs,
  oninstall,
}: {
  items: CatalogItem[];
  installs: Record<string, Install>;
  oninstall: (id: string) => void;
} = $props();
</script>

<div class="grid">
  {#each items as item (item.id)}
    <AgentCard
      name={item.name}
      description={item.description}
      logo={item.logo}
      status={installs[item.id]?.status ?? 'idle'}
      progress={installs[item.id]?.progress ?? 0}
      oninstall={() => oninstall(item.id)}
    />
  {/each}
</div>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: var(--space-5);
  }
</style>
