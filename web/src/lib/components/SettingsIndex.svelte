<script lang="ts">
import Icon from './Icon.svelte';
import type { SettingsCategory } from './SettingsTree.svelte';

/** A category's own page: its pages as links, each with a line about what it holds. */
let { category }: { category: SettingsCategory } = $props();

const pages = $derived(category.add ? [...category.pages, category.add] : category.pages);
</script>

<p class="ask">What do you want to do?</p>
<ul class="links">
  {#each pages as page (page.href)}
    <li>
      <a class="link" href={page.href}>
        <Icon name={page.icon ?? category.icon} />
        <span class="text">
          <span class="title">{page === category.add ? `+ ${page.title}` : page.title}</span>
          {#if page.description}<span class="description">{page.description}</span>{/if}
        </span>
        <Icon name="chevron-right" />
      </a>
    </li>
  {/each}
</ul>

<style>
  .ask {
    padding: var(--space-4) 0 var(--space-5);
    color: var(--grey);
  }

  .links {
    display: grid;
    gap: var(--space-3);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .link {
    display: flex;
    align-items: center;
    gap: var(--space-5);
    min-height: 56px;
    padding: var(--space-4) var(--space-5);
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
    color: var(--fg);
    text-decoration: none;
  }

  .link:hover {
    border-color: var(--bg4, var(--grey-dim));
    background: var(--bg1);
  }

  .text {
    display: grid;
    flex: 1;
    min-width: 0;
  }

  .title {
    color: var(--fg-bright);
  }

  .description {
    overflow: hidden;
    color: var(--grey);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
