<script lang="ts">
import { dependsOn, type StateMachine, usedBy } from '../adapters/state-machines.ts';
import Icon from '../components/Icon.svelte';
import PaneHeader from '../components/PaneHeader.svelte';
import SearchInput from '../components/SearchInput.svelte';
import { stateRole } from './machine-tone.ts';

/** Every machine in the project, as cards; a card opens its diagram. */
let { machines, href }: { machines: StateMachine[]; href: (m: StateMachine) => string } = $props();

let query = $state('');
const words = $derived(query.toLowerCase().split(/\s+/).filter(Boolean));
const haystack = (m: StateMachine) =>
  [m.name, m.typeName, m.description, m.file, ...m.states.map((s) => s.name), ...dependsOn(m)]
    .join(' ')
    .toLowerCase();
const shown = $derived(machines.filter((m) => words.every((w) => haystack(m).includes(w))));
const stateCount = $derived(machines.reduce((n, m) => n + m.states.length, 0));
</script>

<PaneHeader icon="algorithm" title="State machines" meta="{machines.length} machines · {stateCount} states">
  {#snippet trailing()}
    <span class="search"><SearchInput label="Search state machines" placeholder="Search names, states…" bind:value={query} /></span>
  {/snippet}
</PaneHeader>

<div class="body">
  {#if machines.length === 0}
    <p class="empty">No state machines yet: they are docs in the machines folder.</p>
  {:else if shown.length === 0}
    <p class="empty">Nothing matches "{query}".</p>
  {:else}
    <ul class="grid">
      {#each shown as m (m.id)}
        <li>
          <a class="card" href={href(m)}>
            <span class="head">
              <Icon name="algorithm" />
              <span class="name">{m.name}</span>
              <span class="type">{m.typeName}</span>
            </span>
            {#if m.description}<span class="desc">{m.description}</span>{/if}
            <span class="states" aria-label="States">
              {#each m.states as s (s.name)}
                <span class="chip role-tone" data-role={stateRole(m, s.name)}><span class="swatch"></span>{s.name}</span>
              {/each}
            </span>
            <span class="links">
              <span>{m.transitions.length} transitions</span>
              {#if dependsOn(m).length}<span>needs {dependsOn(m).join(', ')}</span>{/if}
              {#if usedBy(m, machines).length}<span>used by {usedBy(m, machines).map((u) => u.name).join(', ')}</span>{/if}
              {#if m.problems.length}<span class="problems">{m.problems.length} problems</span>{/if}
            </span>
          </a>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .search {
    display: block;
    width: min(320px, 40vw);
  }

  .body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: var(--space-7);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(340px, 1fr));
    gap: var(--space-6);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .card {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    height: 100%;
    padding: var(--space-6) var(--space-7);
    border: 1px solid var(--bg3);
    background: var(--bg0);
    color: var(--fg);
    text-decoration: none;
  }

  .card:hover {
    border-color: var(--grey-dim);
    background: var(--bg1);
  }

  .head {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
  }

  .name {
    color: var(--fg-bright);
  }

  .type {
    margin-left: auto;
    color: var(--yellow);
  }

  .desc {
    color: var(--grey);
  }

  .states {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3) var(--space-5);
  }

  .chip {
    display: inline-flex;
    align-items: center;
    gap: var(--space-3);
  }

  .swatch {
    width: 10px;
    height: 10px;
    border: 2px solid var(--tone);
  }

  .links {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1) var(--space-6);
    margin-top: auto;
    color: var(--grey-dim);
  }

  .problems {
    color: var(--red);
  }

  .empty {
    margin: 0;
    color: var(--grey-dim);
  }
</style>
