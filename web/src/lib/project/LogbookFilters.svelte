<script lang="ts">
import Select from '../components/Select.svelte';
import { type LogFilter, parseLogbook } from './logbook.ts';

/** The log book's search and filters, for the pane's top bar. */
let { markdown, filter = $bindable() }: { markdown: string; filter: LogFilter } = $props();

const events = $derived(parseLogbook(markdown));
const any = (label: string, values: string[]) => [
  { value: '', label },
  ...[...new Set(values)].map((v) => ({ value: v, label: v })),
];
</script>

<div class="filters">
  <label class="visually-hidden" for="log-search">Search the log book</label>
  <input id="log-search" class="search" type="search" placeholder="Search events…" bind:value={filter.query} />
  <Select label="Day" hideLabel options={any('Any day', events.map((e) => e.day))} bind:value={filter.day} />
  <Select label="Agent" hideLabel options={any('Any agent', events.map((e) => e.agent))} bind:value={filter.agent} />
  <Select label="Kind" hideLabel options={any('Any kind', events.map((e) => e.kind))} bind:value={filter.kind} />
</div>

<style>
  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-3);
  }

  /* Inputs stay at 16px or more, so phones do not zoom on focus. */
  .search {
    width: 200px;
    min-height: 32px;
    padding: 0 var(--space-4);
    border: 1px solid var(--bg3);
    background: var(--bg0);
    color: var(--fg);
    font: inherit;
    font-size: var(--text);
  }
</style>
