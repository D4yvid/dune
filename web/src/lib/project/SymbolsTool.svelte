<script lang="ts">
import type { CodeSymbol, SymbolKind } from '../adapters/workspace.ts';
import EntitySelect from '../components/EntitySelect.svelte';
import Icon from '../components/Icon.svelte';
import PaneHeader from '../components/PaneHeader.svelte';
import SearchInput from '../components/SearchInput.svelte';
import { KIND_COLOR, KIND_ICON, KIND_LABEL, shortName, symbolSections } from './symbol-tree.ts';

let { projectId, symbols }: { projectId: string; symbols: CodeSymbol[] } = $props();

let query = $state('');
let kind = $state('');
const sections = $derived(symbolSections(symbols, query, kind));
const kinds = $derived.by(() => {
  const order = (Object.keys(KIND_LABEL) as SymbolKind[]).filter((k) =>
    symbols.some((s) => s.kind === k),
  );

  return [
    {
      value: '',
      title: 'Any kind',
      subtitle: `${symbols.length} symbols`,
      icon: 'circuit-board' as const,
    },
    ...order.map((k) => ({
      value: k,
      title: KIND_LABEL[k],
      subtitle: `${symbols.filter((s) => s.kind === k).length}`,
      icon: KIND_ICON[k],
    })),
  ];
});
/** Where a symbol lives: its file, at its line. */
const goTo = (s: { file: string; line?: number }) =>
  `/p/${projectId}/t/source?file=${encodeURIComponent(s.file)}${s.line ? `#L${s.line}` : ''}`;
</script>

<PaneHeader icon="circuit-board" title="Symbols" meta="{symbols.length} in this project">
  {#snippet trailing()}
    <span class="filters">
      <span class="search"
        ><SearchInput label="Search symbols" placeholder="Search names, kinds, files…" bind:value={query} /></span
      >
      <EntitySelect label="Kind" hideLabel options={kinds} bind:value={kind} />
    </span>
  {/snippet}
</PaneHeader>

{#snippet kindIcon(k: SymbolKind)}
  <span class="kind" style:color={KIND_COLOR[k]} title={k}><Icon name={KIND_ICON[k]} /></span>
{/snippet}

<div class="body">
  {#each sections as section (section.head?.name ?? `loose:${section.namespace ?? section.file}`)}
    <section class={['section', { loose: !section.head }]} aria-label={section.head?.name ?? section.namespace ?? section.file}>
      {#if section.head}
        <a class="row head" href={goTo(section.head)}>
          {@render kindIcon(section.head.kind)}
          <span class="name strong">{section.head.name}</span>
          <span class="file">{section.file}:{section.head.line}</span>
          <span class="go">go to <Icon name="arrow-right" /></span>
        </a>
      {:else}
        <a class="row head" href={goTo({ file: section.file })}>
          <span class="kind"><Icon name={section.namespace ? 'folder' : 'file-text'} /></span>
          <span class="name strong">{section.namespace ?? section.file}</span>
          {#if section.namespace}<span class="file">{section.file}</span>{/if}
          <span class="go">go to <Icon name="arrow-right" /></span>
        </a>
      {/if}
      {#if section.members.length > 0}
        <ul class="members">
          {#each section.members as s (s.name)}
            <li>
              <a class="row member" href={goTo(s)}>
                {@render kindIcon(s.kind)}
                <span class="name">{s.signature ?? shortName(s)}</span>
                <span class="line">:{s.line}</span>
                <span class="go">go to <Icon name="arrow-right" /></span>
              </a>
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  {:else}
    <p class="empty">No symbol matches.</p>
  {/each}
</div>

<style>
  .filters {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }

  .search {
    width: 260px;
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
    padding: 0 var(--space-4);
    color: inherit;
    text-decoration: none;
  }

  /* The container is a card of its own; its members hang beneath it. */
  .head {
    min-height: 36px;
    border: 1px solid var(--bg3);
    background: var(--bg0);
  }

  .loose .head {
    background: transparent;
  }

  .row:hover {
    background: var(--bg1);
  }

  .head:hover {
    border-color: var(--grey-dim);
  }

  /* Members hang on one rail under their container's icon. */
  .members {
    margin: 0 0 0 calc(var(--space-4) + 9px);
    padding: var(--space-1) 0 0 calc(var(--space-3) - 1px);
    border-left: 2px solid var(--bg3);
    list-style: none;
  }

  .kind {
    display: flex;
    flex: none;
    color: var(--grey);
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

  .file,
  .line {
    overflow: hidden;
    color: var(--grey-dim);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* Every row goes to its code; the cue shows on hover and keyboard focus only. */
  .go {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space-2);
    margin-left: auto;
    color: var(--fg-bright);
    visibility: hidden;
  }

  .row:hover .go,
  .row:focus-visible .go {
    visibility: visible;
  }

  .empty {
    color: var(--grey-dim);
  }
</style>
