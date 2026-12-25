<script lang="ts">
import Button from '../../components/Button.svelte';
import Icon from '../../components/Icon.svelte';
import type { IconName } from '../../icons/paths.ts';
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

const id = $props.id();

const groups: { key: string; title: string; icon: IconName; what: string; items: CatalogItem[] }[] =
  $derived([
    {
      key: 'agents',
      title: 'Agents',
      icon: 'robot',
      what: 'Run in their own sandbox',
      items: agents,
    },
    { key: 'tools', title: 'Tools', icon: 'tools', what: "On every agent's PATH", items: tools },
    {
      key: 'languages',
      title: 'Languages',
      icon: 'code',
      what: 'Toolchains and language servers',
      items: languages,
    },
  ]);
</script>

<div class="summary">
  <div class="groups">
    {#each groups as group (group.key)}
      <section class="group" aria-labelledby="{id}-{group.key}">
        <header class="head">
          <span class="glyph"><Icon name={group.icon} size="large" /></span>
          <span class="text">
            <span class="name-row">
              <h2 class="name" id="{id}-{group.key}">{group.title}</h2>
              <span class="count">{group.items.length}</span>
            </span>
            <span class="what">{group.what}</span>
          </span>
        </header>
        {#if group.items.length === 0}
          <p class="none">None yet</p>
        {:else}
          <ul class="items">
            {#each group.items as item (item.id)}
              <li class="item">
                <img src={item.logo} alt="" width="16" height="16" />
                <span class="item-name">{item.name}</span>
              </li>
            {/each}
          </ul>
        {/if}
      </section>
    {/each}
  </div>
  <p class="later">You can change any of this later in settings.</p>
  <div class="actions">
    <Button onclick={onback}>Back</Button>
    <Button variant="primary" onclick={onfinish}>Open dune</Button>
  </div>
</div>

<style>
  .summary {
    display: grid;
    justify-items: center;
    gap: var(--space-7);
    width: 100%;
  }

  /* Three cards side by side; stacked on narrow screens. */
  .groups {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--space-5);
    width: 100%;
    text-align: left;
  }

  @media (max-width: 720px) {
    .groups {
      grid-template-columns: 1fr;
    }
  }

  .group {
    display: grid;
    align-content: start;
    gap: var(--space-5);
    padding: var(--space-5);
    border-left: var(--accent-w) solid var(--purple);
    background: var(--bg0);
  }

  .head {
    display: flex;
    align-items: center;
    gap: var(--space-5);
  }

  .glyph {
    display: flex;
    flex: none;
    color: var(--purple);
  }

  .text {
    display: grid;
    min-width: 0;
  }

  .name-row {
    display: flex;
    align-items: baseline;
    gap: var(--space-3);
  }

  .name {
    color: var(--fg-bright);
  }

  .count {
    padding: 0 var(--space-2);
    background: var(--bg3);
    color: var(--fg);
    font-size: var(--text-small);
  }

  .what {
    color: var(--grey);
    font-size: var(--text-small);
  }

  .items {
    display: grid;
    gap: var(--space-3);
    padding: 0;
    list-style: none;
  }

  .item {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-width: 0;
  }

  .item-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .none {
    color: var(--grey-dim);
  }

  .later {
    color: var(--grey);
    font-size: var(--text-small);
  }

  .actions {
    display: flex;
    gap: var(--space-4);
  }
</style>
