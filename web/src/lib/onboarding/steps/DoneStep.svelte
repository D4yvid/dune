<script lang="ts">
import Button from '../../components/Button.svelte';
import type { CatalogItem } from '../catalog.ts';

let {
  agents,
  tools,
  languages,
  onback,
  onfinish,
}: {
  agents: CatalogItem[];
  tools: CatalogItem[];
  languages: CatalogItem[];
  onback: () => void;
  onfinish: () => void;
} = $props();

const groups = $derived([
  { title: 'Agents', items: agents },
  { title: 'Tools', items: tools },
  { title: 'Languages', items: languages },
]);
</script>

<div class="summary">
  {#each groups as group (group.title)}
    <section class="group">
      <h3 class="title">{group.title}</h3>
      {#if group.items.length === 0}
        <p class="none">None yet. You can add them later in settings.</p>
      {:else}
        <ul class="items">
          {#each group.items as item (item.id)}
            <li class="item"><img src={item.logo} alt="" width="16" height="16" /> {item.name}</li>
          {/each}
        </ul>
      {/if}
    </section>
  {/each}
  <div class="actions">
    <Button onclick={onback}>Back</Button>
    <Button variant="primary" onclick={onfinish}>Open dune</Button>
  </div>
</div>

<style>
  .summary {
    display: grid;
    gap: var(--space-7);
  }

  .title {
    margin-bottom: var(--space-3);
    color: var(--grey);
    font-size: var(--text-small);
  }

  .items {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3) var(--space-6);
    padding: 0;
    list-style: none;
  }

  .item {
    display: inline-flex;
    align-items: center;
    gap: var(--space-3);
  }

  .actions {
    display: flex;
    gap: var(--space-4);
  }

  .none {
    color: var(--grey-dim);
  }
</style>
