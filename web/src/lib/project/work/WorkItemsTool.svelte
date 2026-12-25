<script lang="ts">
import { goto } from '$app/navigation';
import { page } from '$app/state';
import { workItems, workspace } from '../../adapters/index.ts';
import Icon from '../../components/Icon.svelte';
import PaneHeader from '../../components/PaneHeader.svelte';
import SearchInput from '../../components/SearchInput.svelte';
import WorkBoard from './WorkBoard.svelte';
import WorkList from './WorkList.svelte';
import { workVersion } from './work-live.svelte.ts';

/** The project's work: a list by default (`?view=board` for the board), scoped by tabs and a search. */
let { projectId }: { projectId: string } = $props();

const version = workVersion();

const all = $derived.by(() => {
  void version.value;

  return workItems.list(projectId);
});
const agents = $derived(workspace.agents(projectId));
const view = $derived(page.url.searchParams.get('view') === 'board' ? 'board' : 'list');
const setView = (next: 'list' | 'board') => {
  const url = new URL(page.url.href);

  if (next === 'board') url.searchParams.set('view', 'board');
  else url.searchParams.delete('view');

  void goto(url, { replace: true });
};

const SCOPES = {
  all: { label: 'All', keep: () => true },
  active: {
    label: 'Active',
    keep: (s: string) => s === 'in_progress' || s === 'review' || s === 'blocked',
  },
  ready: { label: 'Up next', keep: (s: string) => s === 'ready' || s === 'backlog' },
  done: { label: 'Done', keep: (s: string) => s === 'done' },
} as const;
type Scope = keyof typeof SCOPES;
let scope = $state<Scope>('all');
let query = $state('');
const words = $derived(query.toLowerCase().split(/\s+/).filter(Boolean));
const items = $derived(
  all.filter(
    (w) =>
      SCOPES[scope].keep(w.state) &&
      words.every((word) =>
        `${w.id} ${w.title} ${w.kind} ${w.assignee ?? ''}`.toLowerCase().includes(word),
      ),
  ),
);
</script>

<PaneHeader icon="git-pull-request" title="Work items" meta="{all.length} items">
  {#snippet trailing()}
    <span class="segmented" role="group" aria-label="Show work as">
      <button type="button" aria-pressed={view === 'list'} onclick={() => setView('list')}><Icon name="notebook" /> List</button>
      <button type="button" aria-pressed={view === 'board'} onclick={() => setView('board')}><Icon name="analytics" /> Board</button>
    </span>
  {/snippet}
</PaneHeader>

<div class="bar">
  <span class="segmented scopes" role="group" aria-label="Scope">
    {#each Object.entries(SCOPES) as [key, s] (key)}
      <button type="button" aria-pressed={scope === key} onclick={() => (scope = key as Scope)}>{s.label}</button>
    {/each}
  </span>
  <span class="search"><SearchInput label="Search work items" placeholder="Search titles, ids, agents…" bind:value={query} /></span>
</div>

{#if view === 'board'}
  <WorkBoard {projectId} {items} {agents} onmove={(id, state) => workItems.update(id, { state })} />
{:else}
  <WorkList {projectId} {items} {agents} />
{/if}

<style>
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    padding: var(--space-5) var(--space-6);
  }

  .scopes {
    gap: var(--space-3);
  }

  .search {
    width: min(320px, 100%);
  }
</style>
