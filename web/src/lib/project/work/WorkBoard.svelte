<script lang="ts">
import type { WorkItemEntry } from '../../adapters/work-items.ts';
import type { Agent, WorkItemState } from '../../proto/index.ts';
import Avatar from '../../components/Avatar.svelte';
import PriorityGlyph from './PriorityGlyph.svelte';
import StateGlyph from './StateGlyph.svelte';
import WorkField from './WorkField.svelte';
import WorkLabels from './WorkLabels.svelte';
import { STATE_LABEL, STATES, shortDate } from './work-tone.ts';

/** Linear's board: a column per state that holds work, the empty ones listed aside; drag a card to move it. */
let {
  projectId,
  items,
  agents,
  onmove,
}: {
  projectId: string;
  items: WorkItemEntry[];
  agents: Agent[];
  onmove: (id: string, state: WorkItemState) => void;
} = $props();

const inState = (state: WorkItemState) => items.filter((w) => w.state === state);
const shown = $derived(STATES.filter((s) => inState(s).length > 0));
const hidden = $derived(STATES.filter((s) => inState(s).length === 0));
const pictureOf = (name: string | null) => agents.find((a) => a.name === name)?.picture ?? null;

let dragging = $state('');
let over = $state<WorkItemState | ''>('');
const drop = (state: WorkItemState) => (event: DragEvent) => {
  event.preventDefault();
  const id = event.dataTransfer?.getData('text/plain') || dragging;

  if (id) onmove(id, state);

  dragging = '';
  over = '';
};
const target = (state: WorkItemState) => ({
  ondragover: (event: DragEvent) => {
    event.preventDefault();
    over = state;
  },
  ondragleave: () => (over = ''),
  ondrop: drop(state),
});
</script>

<div class="board">
  <div class="columns">
    {#each shown as state (state)}
      <section class="column" aria-label={STATE_LABEL[state]} data-over={over === state} {...target(state)}>
        <header class="head">
          <StateGlyph {state} />
          <span class="title">{STATE_LABEL[state]}</span>
          <span class="count">{inState(state).length}</span>
        </header>
        <ul class="cards">
          {#each inState(state) as item (item.id)}
            <li
              class="card"
              draggable="true"
              data-dragging={dragging === item.id}
              ondragstart={(event) => {
                dragging = item.id;
                event.dataTransfer?.setData('text/plain', item.id);
              }}
              ondragend={() => (dragging = '')}
            >
              <div class="top">
                <span class="id">{item.id}</span>
                <WorkField {item} field="assignee">
                  {#if item.assignee}<Avatar name={item.assignee} src={pictureOf(item.assignee)} size={20} />{:else}<span class="nobody"></span>{/if}
                </WorkField>
              </div>
              <div class="name">
                <WorkField {item} field="state"><StateGlyph state={item.state} /></WorkField>
                <a href="/p/{projectId}/w/{item.id}" draggable="false">{item.title}</a>
              </div>
              <div class="chips">
                <WorkField {item} field="priority"><span class="chip"><PriorityGlyph priority={item.priority} /></span></WorkField>
                <WorkLabels {item} />
              </div>
              <span class="date">Updated {shortDate(item.updated_at)}</span>
            </li>
          {/each}
        </ul>
      </section>
    {/each}
  </div>

  {#if hidden.length}
    <aside class="hidden" aria-label="Hidden columns">
      <h2>Hidden columns</h2>
      <ul>
        {#each hidden as state (state)}
          <li class="hidden-row" data-over={over === state} {...target(state)}>
            <StateGlyph {state} />
            <span class="title">{STATE_LABEL[state]}</span>
            <span class="count">0</span>
          </li>
        {/each}
      </ul>
    </aside>
  {/if}
</div>

<style>
  .board {
    display: flex;
    flex: 1;
    gap: var(--space-7);
    min-height: 0;
    padding: var(--space-6);
    overflow: auto;
  }

  .columns {
    display: flex;
    flex: 1;
    gap: var(--space-6);
    min-width: 0;
  }

  .column {
    display: flex;
    flex: none;
    flex-direction: column;
    width: 320px;
    min-height: 0;
    border: 1px solid transparent;
    background: var(--bg-dim);
  }

  .column[data-over='true'],
  .hidden-row[data-over='true'] {
    border-color: var(--purple);
  }

  .head,
  .hidden-row {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
  }

  .head {
    height: 40px;
    padding: 0 var(--space-6);
    color: var(--fg-bright);
  }

  .count {
    color: var(--grey);
  }

  .cards,
  .hidden ul {
    display: grid;
    align-content: start;
    gap: var(--space-4);
    margin: 0;
    padding: 0 var(--space-4) var(--space-4);
    overflow-y: auto;
    list-style: none;
  }

  .card {
    display: grid;
    gap: var(--space-4);
    padding: var(--space-5) var(--space-6);
    border: 1px solid var(--bg3);
    background: var(--bg0);
    cursor: grab;
  }

  .card:hover {
    border-color: var(--grey-dim);
  }

  .card[data-dragging='true'] {
    opacity: 0.4;
  }

  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .id,
  .date {
    color: var(--grey);
  }

  .name {
    display: flex;
    align-items: flex-start;
    gap: var(--icon-gap);
    margin: 0;
    color: var(--fg-bright);
    text-decoration: none;
  }

  .name a {
    color: inherit;
    text-decoration: none;
  }

  .name a:hover {
    text-decoration: underline;
  }

  .name :global(.glyph) {
    margin-top: 4px;
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2) var(--space-3);
  }

  .hidden {
    flex: none;
    width: 280px;
  }

  .hidden h2 {
    margin: var(--space-4) 0 var(--space-5);
    color: var(--grey);
    font-size: inherit;
    font-weight: normal;
  }

  .hidden ul {
    padding: 0;
  }

  .hidden-row {
    height: 40px;
    padding: 0 var(--space-6);
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
    color: var(--fg);
  }

  .hidden-row .count {
    margin-left: auto;
  }

  .nobody {
    width: 20px;
    height: 20px;
    border: 2px dashed var(--grey-dim);
  }
</style>
