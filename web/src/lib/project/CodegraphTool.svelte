<script lang="ts">
import type { CodeSymbol } from '../adapters/workspace.ts';
import TextInput from '../components/TextInput.svelte';

let { symbols }: { symbols: CodeSymbol[] } = $props();

let query = $state('');
const shown = $derived.by(() => {
  const q = query.trim().toLowerCase();

  return q
    ? symbols.filter((s) => s.name.toLowerCase().includes(q) || s.file.toLowerCase().includes(q))
    : symbols;
});
</script>

<div class="search">
  <TextInput label="Search symbols" hideLabel type="search" placeholder="Search symbols" bind:value={query} />
</div>
<table class="rows">
  <tbody>
    {#each shown as symbol (`${symbol.file}:${symbol.line}:${symbol.name}`)}
      <tr>
        <td class="kind">{symbol.kind}</td>
        <td class="name">{symbol.name}</td>
        <td class="where">{symbol.file}:{symbol.line}</td>
      </tr>
    {/each}
  </tbody>
</table>
{#if shown.length === 0}<p class="empty">No symbol matches.</p>{/if}

<style>
  .search {
    padding: var(--space-5) var(--space-7) 0;
  }

  .rows {
    width: 100%;
    border-collapse: collapse;
  }

  td {
    padding: var(--space-2) var(--space-4);
  }

  td:first-child {
    padding-left: var(--space-7);
  }

  .kind {
    width: 1%;
    color: var(--purple);
    font-size: var(--text-small);
  }

  .name {
    color: var(--fg-bright);
  }

  .where {
    color: var(--grey);
    font-size: var(--text-small);
    overflow-wrap: anywhere;
  }

  .empty {
    padding: var(--space-5) var(--space-7);
    color: var(--grey-dim);
  }
</style>
