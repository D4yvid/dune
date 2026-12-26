<script lang="ts" module>
import type { Snippet } from 'svelte';

/** One thing in a settings list: an agent, a machine. */
export type SettingsEntity = {
  id: string;
  title: string;
  subtitle?: string;
  href: string;
  /** Searched too, not shown: a role, an engine. */
  keywords?: string;
  badge?: string;
};
</script>

<script lang="ts">
import Icon from './Icon.svelte';
import SearchInput from './SearchInput.svelte';

/**
 * A searchable list of things to manage, each a link to its own page: its picture, title and a
 * line about it. `tools` sits beside the search (a New button); `picture` draws each one's lead.
 */
let {
  noun,
  items,
  picture,
  tools,
}: {
  /** What they are, plural: "agents". */
  noun: string;
  items: SettingsEntity[];
  picture?: Snippet<[SettingsEntity]>;
  tools?: Snippet;
} = $props();

let query = $state('');
const shown = $derived.by(() => {
  const q = query.trim().toLowerCase();

  return q === ''
    ? items
    : items.filter((i) => `${i.title} ${i.subtitle ?? ''} ${i.keywords ?? ''}`.toLowerCase().includes(q));
});
</script>

<div class="bar">
  <div class="search"><SearchInput label="Search {noun}" bind:value={query} /></div>
  {#if tools}{@render tools()}{/if}
</div>
<ul class="list">
  {#each shown as item (item.id)}
    <li>
      <a class="item" href={item.href}>
        {#if picture}<span class="lead">{@render picture(item)}</span>{/if}
        <span class="text">
          <span class="title">{item.title}{#if item.badge}<span class="badge">{item.badge}</span>{/if}</span>
          {#if item.subtitle}<span class="subtitle">{item.subtitle}</span>{/if}
        </span>
        <Icon name="chevron-right" />
      </a>
    </li>
  {:else}
    <li class="none">No {noun} match "{query.trim()}".</li>
  {/each}
</ul>

<style>
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
    margin-bottom: var(--space-4);
  }

  .search {
    flex: 1;
    min-width: 220px;
  }

  .list {
    display: grid;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li + li {
    border-top: 1px solid var(--bg2);
  }

  .item {
    display: flex;
    align-items: center;
    gap: var(--space-5);
    min-height: 56px;
    padding: var(--space-4) var(--space-3);
    color: var(--fg);
    text-decoration: none;
  }

  .item:hover {
    background: var(--bg1);
  }

  .lead {
    display: flex;
    flex: none;
  }

  .text {
    display: grid;
    flex: 1;
    min-width: 0;
  }

  .title {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    color: var(--fg-bright);
  }

  .badge {
    padding: 0 var(--space-2);
    background: var(--bg-purple);
    color: var(--purple);
    font-size: var(--text-small);
  }

  .subtitle {
    overflow: hidden;
    color: var(--grey);
    font-size: var(--text-small);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .none {
    padding: var(--space-5) 0;
    color: var(--grey-dim);
  }
</style>
