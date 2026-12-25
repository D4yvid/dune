<script lang="ts">
import type { CodeSymbol, SymbolKind } from '../adapters/workspace.ts';
import Icon from '../components/Icon.svelte';
import PaneHeader from '../components/PaneHeader.svelte';
import SearchInput from '../components/SearchInput.svelte';
import { KIND_ICON, shortName, symbolSections } from './symbol-tree.ts';

let { projectId, symbols }: { projectId: string; symbols: CodeSymbol[] } = $props();

let query = $state('');
const sections = $derived(symbolSections(symbols, query));
const CALLABLE: ReadonlySet<SymbolKind> = new Set(['method', 'function']);
const source = (s: { file: string; line?: number }) =>
  `/p/${projectId}/t/source?file=${encodeURIComponent(s.file)}${s.line ? `#L${s.line}` : ''}`;
</script>

<PaneHeader icon="circuit-board" title="Symbols" meta="{symbols.length} in this project">
  {#snippet trailing()}
    <span class="search"><SearchInput label="Search symbols" placeholder="Search names, kinds, files…" bind:value={query} /></span>
  {/snippet}
</PaneHeader>

{#snippet member(s: CodeSymbol)}
  <li class="row member">
    <span class="kind" data-kind={s.kind} title={s.kind}><Icon name={KIND_ICON[s.kind]} /></span>
    <span class="name">{s.signature ?? shortName(s)}</span>
    {#if CALLABLE.has(s.kind)}
      <a class="view" href={source(s)}>view {s.kind}</a>
    {/if}
  </li>
{/snippet}

<div class="body">
  {#each sections as section (section.head?.name ?? `file:${section.file}`)}
    <section class="section" aria-label={section.head?.name ?? section.file}>
      <div class="row head">
        {#if section.head}
          <span class="kind" data-kind={section.head.kind} title={section.head.kind}
            ><Icon name={KIND_ICON[section.head.kind]} /></span
          >
          <span class="name strong">{section.head.name}</span>
          <span class="file">{section.file}:{section.head.line}</span>
        {:else}
          <span class="kind"><Icon name="file-text" /></span>
          <span class="name strong">{section.file}</span>
        {/if}
        <a class="view" href={source({ file: section.file, line: section.head?.line })}>view file</a>
      </div>
      {#if section.members.length > 0}
        <ul class="members">
          {#each section.members as s (s.name)}{@render member(s)}{/each}
        </ul>
      {/if}
    </section>
  {:else}
    <p class="empty">No symbol matches.</p>
  {/each}
</div>

<style>
  .search {
    width: 280px;
  }

  .body {
    display: grid;
    flex: 1;
    align-content: start;
    gap: var(--space-5);
    min-height: 0;
    padding: var(--space-5) var(--space-7);
    overflow-y: auto;
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    min-height: var(--item-height);
    padding: 0 var(--space-3);
  }

  .row:hover {
    background: var(--bg-dim);
  }

  /* Members hang on one rail under their container's icon. */
  .members {
    margin: 0 0 0 calc(var(--space-3) + 8px);
    padding: 0 0 0 calc(var(--space-3) - 2px);
    border-left: 2px solid var(--bg3);
    list-style: none;
  }

  .kind {
    display: flex;
    flex: none;
    color: var(--grey);
  }

  .kind[data-kind='class'] {
    color: var(--yellow);
  }

  .kind[data-kind='struct'] {
    color: var(--orange);
  }

  .kind[data-kind='interface'] {
    color: var(--blue);
  }

  .kind[data-kind='enum'] {
    color: var(--aqua);
  }

  .kind[data-kind='method'],
  .kind[data-kind='function'] {
    color: var(--purple);
  }

  .kind[data-kind='field'] {
    color: var(--green);
  }

  .kind[data-kind='constant'] {
    color: var(--red);
  }

  .name {
    min-width: 0;
    overflow: hidden;
    color: var(--fg);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .strong {
    color: var(--fg-bright);
  }

  .file {
    overflow: hidden;
    color: var(--grey-dim);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .view {
    flex: none;
    margin-left: auto;
    padding: 0 var(--space-3);
    border: 1px solid var(--bg3);
    color: var(--grey);
    text-decoration: none;
  }

  .view:hover {
    border-color: var(--purple);
    color: var(--fg-bright);
  }

  .empty {
    color: var(--grey-dim);
  }
</style>
