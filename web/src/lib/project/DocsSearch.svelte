<script lang="ts">
import { workspace } from '../adapters/index.ts';
import type { DocEntry } from '../adapters/workspace.ts';
import Icon from '../components/Icon.svelte';
import PaneHeader from '../components/PaneHeader.svelte';
import { searchDocs } from './doc-search.ts';
import { folderLabel } from './doc-tree.ts';
import { liveWorkspace } from './live.svelte.ts';

let { projectId }: { projectId: string } = $props();

const live = liveWorkspace();
let query = $state('');

/** Folder paths by name, with '' (loose docs) last. */
const looseLast = (a: string, b: string) =>
  Number(a === '') - Number(b === '') || a.localeCompare(b);

const docs = $derived.by(() => {
  void live.revision;

  return workspace.docs(projectId);
});
const hits = $derived(searchDocs(docs, query));
/** Without a query: every doc, grouped by its folder path, loose docs last. */
const groups = $derived.by(() => {
  const paths = [...new Set(docs.map((d) => d.folder ?? ''))].sort(looseLast);

  return paths.map((path) => ({ path, docs: docs.filter((d) => (d.folder ?? '') === path) }));
});
</script>

{#snippet entry(doc: DocEntry, snippet: string | null)}
  <a class="doc" href="/p/{projectId}/d/{doc.id}">
    <Icon name={doc.icon} />
    <span class="text">
      <span class="title">{doc.title}</span>
      {#if snippet}<span class="snippet">{snippet}</span>{/if}
    </span>
    {#if doc.folder}<span class="folder">{doc.folder.split('/').map(folderLabel).join(' / ')}</span>{/if}
  </a>
{/snippet}

<PaneHeader icon="file-text" title="Docs" meta="{docs.length} docs" />
<div class="body">
  <label class="visually-hidden" for="docs-search">Search docs</label>
  <input id="docs-search" class="search" type="search" placeholder="Search titles and text…" bind:value={query} />
  {#if query.trim()}
    {#each hits as { doc, snippet } (doc.id)}
      {@render entry(doc, snippet)}
    {:else}
      <p class="empty">No doc mentions “{query.trim()}”.</p>
    {/each}
  {:else}
    {#each groups as group (group.path)}
      <h2 class="group">{group.path ? group.path.split('/').map(folderLabel).join(' / ') : 'Other docs'}</h2>
      {#each group.docs as doc (doc.id)}{@render entry(doc, null)}{/each}
    {/each}
  {/if}
</div>

<style>
  .body {
    flex: 1;
    min-height: 0;
    display: grid;
    align-content: start;
    gap: var(--space-2);
    padding: var(--space-6);
    overflow-y: auto;
  }

  /* Inputs stay at 16px or more, so phones do not zoom on focus. */
  .search {
    margin-bottom: var(--space-4);
    padding: var(--space-4) var(--space-5);
    border: 1px solid var(--bg3);
    background: var(--bg0);
    color: var(--fg);
    font: inherit;
    font-size: var(--text);
  }

  .group {
    margin-top: var(--space-4);
    color: var(--fg);
    font-size: var(--text-small);
    font-weight: bold;
  }

  .doc {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    padding: var(--space-3) var(--space-4);
    color: var(--grey);
    text-decoration: none;
  }

  .doc:hover {
    background: var(--bg1);
    color: var(--fg-bright);
  }

  .text {
    display: grid;
    flex: 1;
    min-width: 0;
  }

  .title {
    color: var(--fg);
  }

  .snippet,
  .folder {
    overflow: hidden;
    color: var(--grey-dim);
    font-size: var(--text-small);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .empty {
    color: var(--grey-dim);
  }
</style>
