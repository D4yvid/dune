<script lang="ts">
import type { WorkItemEntry } from '../../adapters/work-items.ts';
import type { Agent, WorkItemState } from '../../proto/index.ts';
import Avatar from '../../components/Avatar.svelte';
import Icon from '../../components/Icon.svelte';
import PriorityGlyph from './PriorityGlyph.svelte';
import StateGlyph from './StateGlyph.svelte';
import WorkField from './WorkField.svelte';
import WorkLabels from './WorkLabels.svelte';
import { STATE_LABEL, STATES, shortDate } from './work-tone.ts';

/** Linear's list: urgent work first, then a folding group per state, one dense row per item. */
let { projectId, items, agents }: { projectId: string; items: WorkItemEntry[]; agents: Agent[] } =
  $props();

type Group = { key: string; title: string; state: WorkItemState | null; items: WorkItemEntry[] };
const urgent = (w: WorkItemEntry) => w.priority === 1 && w.state !== 'done';
const groups = $derived<Group[]>(
  [
    { key: 'urgent', title: 'Urgent', state: null, items: items.filter(urgent) },
    ...STATES.map((state) => ({
      key: state,
      title: STATE_LABEL[state],
      state,
      items: items.filter((w) => w.state === state && !urgent(w)),
    })),
  ].filter((g) => g.items.length > 0),
);
let folded = $state<Record<string, boolean>>({ done: true });
const pictureOf = (name: string | null) => agents.find((a) => a.name === name)?.picture ?? null;
</script>

<div class="list">
  {#each groups as group (group.key)}
    <section aria-label={group.title}>
      <button type="button" class="group" aria-expanded={!folded[group.key]} onclick={() => (folded = { ...folded, [group.key]: !folded[group.key] })}>
        <span class="fold" data-open={!folded[group.key]}><Icon name="chevron-down" /></span>
        {#if group.state}<StateGlyph state={group.state} />{:else}<PriorityGlyph priority={1} />{/if}
        <span class="title">{group.title}</span>
        <span class="count">{group.items.length}</span>
      </button>
      {#if !folded[group.key]}
        <ul class="rows">
          {#each group.items as item (item.id)}
            <li class="row">
              <WorkField {item} field="priority"><PriorityGlyph priority={item.priority} /></WorkField>
              <span class="id">{item.id}</span>
              <WorkField {item} field="state"><StateGlyph state={item.state} /></WorkField>
              <a class="name" href="/p/{projectId}/w/{item.id}">{item.title}</a>
              <span class="labels"><WorkLabels {item} /></span>
              <WorkField {item} field="assignee">
                {#if item.assignee}<Avatar name={item.assignee} src={pictureOf(item.assignee)} size={20} />{:else}<span class="nobody"></span>{/if}
              </WorkField>
              <span class="date">{shortDate(item.updated_at)}</span>
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  {/each}
</div>

<style>
  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: var(--space-4) var(--space-6) var(--space-7);
  }

  .group {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    width: 100%;
    height: 36px;
    margin-top: var(--space-3);
    padding: 0 var(--space-5);
    border: 0;
    background: var(--bg1);
    color: var(--fg-bright);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .group:hover {
    background: var(--bg3);
  }

  .count {
    color: var(--grey);
  }

  .rows {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  /* The title's link stretches over the row; the fields sit above it and open their own choices. */
  .row {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-5);
    height: 40px;
    padding: 0 var(--space-5) 0 calc(var(--space-5) + 18px);
    border-bottom: 1px solid var(--bg1);
  }

  .row:hover {
    background: var(--bg1);
  }

  .id {
    flex: none;
    width: 7ch;
    color: var(--grey);
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--fg-bright);
    text-decoration: none;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .name::after {
    position: absolute;
    inset: 0;
    content: '';
  }

  .labels {
    display: flex;
    flex: none;
    gap: var(--space-3);
  }

  .nobody {
    width: 20px;
    height: 20px;
    border: 2px dashed var(--grey-dim);
  }

  .date {
    flex: none;
    width: 6ch;
    color: var(--grey);
    text-align: right;
  }

  @media (max-width: 720px) {
    .labels {
      display: none;
    }
  }
</style>
