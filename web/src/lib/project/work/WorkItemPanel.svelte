<script lang="ts">
import { workItems, workspace } from '../../adapters/index.ts';
import type { WorkItemState } from '../../proto/index.ts';
import Avatar from '../../components/Avatar.svelte';
import Icon from '../../components/Icon.svelte';
import PanelSection from '../../components/PanelSection.svelte';
import Select from '../../components/Select.svelte';
import type { IconName } from '../../icons/paths.ts';
import PriorityGlyph from './PriorityGlyph.svelte';
import StateGlyph from './StateGlyph.svelte';
import { workVersion } from './work-live.svelte.ts';
import {
  KIND_COLOR,
  KIND_LABEL,
  LABEL_COLOR,
  PRIORITY_LABEL,
  STATE_LABEL,
  STATES,
} from './work-tone.ts';

/** Beside an open work item: its properties and labels as borderless selects, and the items around it. */
let { projectId, itemId }: { projectId: string; itemId: string } = $props();

const NOBODY = '';
const version = workVersion();
const items = $derived.by(() => {
  void version.value;

  return workItems.list(projectId);
});
const item = $derived(items.find((w) => w.id === itemId));
const teams = $derived(workspace.teams(projectId));
const agents = $derived(workspace.agents(projectId));
const waitsOn = $derived(items.filter((w) => item?.depends_on.includes(w.id)));
const blocks = $derived(items.filter((w) => w.depends_on.includes(itemId)));
const stateOptions = STATES.map((s) => ({ value: s, label: STATE_LABEL[s] }));
const priorityOptions = [1, 2, 3, 4, 0].map((p) => ({
  value: String(p),
  label: PRIORITY_LABEL[p] ?? '',
}));
const teamOptions = $derived(
  teams.map((t) => ({ value: t.id, label: t.name, icon: t.icon as IconName })),
);
const agentOptions = $derived([
  { value: NOBODY, label: 'Unassigned', icon: 'user' as IconName },
  ...agents.map((a) => ({ value: a.name, label: a.name })),
]);
const labelOptions = $derived(
  Object.keys(LABEL_COLOR)
    .filter((l) => !item?.labels.includes(l))
    .map((l) => ({ value: l, label: l })),
);
const pictureOf = (name: string) => agents.find((a) => a.name === name)?.picture ?? null;
</script>

{#snippet related(list: typeof items)}
  {#each list as w (w.id)}
    <a class="row link" href="/p/{projectId}/w/{w.id}">
      <span class="lead"><StateGlyph state={w.state} /></span><span class="id">{w.id}</span><span class="ellipsis">{w.title}</span>
    </a>
  {/each}
{/snippet}

{#snippet stateLead(value: string)}<StateGlyph state={value as WorkItemState} />{/snippet}
{#snippet priorityLead(value: string)}<PriorityGlyph priority={Number(value)} />{/snippet}
{#snippet agentLead(value: string)}
  {#if value === NOBODY}<Icon name="user" />{:else}<Avatar name={value} src={pictureOf(value)} size={18} />{/if}
{/snippet}

{#if item}
  <div class="panel">
    <PanelSection title="Properties">
      <div class="row">
        <Select borderless chevron={false} hideLabel label="State" options={stateOptions} value={item.state} lead={stateLead}
          onchange={(next) => workItems.update(itemId, { state: next as WorkItemState })} />
      </div>
      <div class="row">
        <Select borderless chevron={false} hideLabel label="Team" options={teamOptions} value={item.team_id ?? ''}
          onchange={(next) => workItems.update(itemId, { team_id: next })} />
      </div>
      <div class="row">
        <Select borderless chevron={false} hideLabel label="Priority" options={priorityOptions} value={String(item.priority)}
          lead={priorityLead} onchange={(next) => workItems.update(itemId, { priority: Number(next) })} />
      </div>
      <div class="row">
        <Select borderless chevron={false} hideLabel label="Assigned to" options={agentOptions} value={item.assignee ?? NOBODY}
          lead={agentLead} onchange={(next) => workItems.update(itemId, { assignee: next === NOBODY ? null : next })} />
      </div>
      <p class="row dim"><span class="lead"><Icon name="user" /></span>Created by {item.creator}</p>
    </PanelSection>

    <PanelSection title="Labels">
      <div class="labels">
        <span class="chip" style:--tone={KIND_COLOR[item.kind]}><span class="dot"></span>{KIND_LABEL[item.kind]}</span>
        {#if item.severity}<span class="chip" style:--tone="var(--orange)"><span class="dot"></span>severity {item.severity}</span>{/if}
        {#each item.labels as label (label)}
          <span class="chip" style:--tone={LABEL_COLOR[label] ?? 'var(--grey)'}>
            <span class="dot"></span>{label}
            <button type="button" class="remove" aria-label="Remove {label}"
              onclick={() => workItems.update(itemId, { labels: item.labels.filter((l) => l !== label) })}><Icon name="close" /></button>
          </span>
        {/each}
        {#if labelOptions.length}
          {#key item.labels.join()}
            <Select chip chevron={false} hideLabel label="Add label" placeholder="Add label" icon="plus" options={labelOptions}
              onchange={(next) => workItems.update(itemId, { labels: [...item.labels, next] })} />
          {/key}
        {/if}
      </div>
    </PanelSection>

    {#if waitsOn.length}<PanelSection title="Waits on · {waitsOn.length}">{@render related(waitsOn)}</PanelSection>{/if}
    {#if blocks.length}<PanelSection title="Blocks · {blocks.length}">{@render related(blocks)}</PanelSection>{/if}
  </div>
{/if}

<style>
  .panel {
    padding-bottom: var(--space-6);
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    min-height: var(--item-height);
    margin: 0;
    padding: 0 var(--space-6);
    color: var(--fg);
    text-decoration: none;
  }

  .row > :global(.select) {
    flex: 1;
    min-width: 0;
  }

  .lead {
    display: grid;
    flex: none;
    place-items: center;
    width: 18px;
    height: 18px;
  }

  .link:hover {
    background: var(--bg1);
  }

  .dim,
  .id {
    color: var(--grey);
  }

  .id {
    flex: none;
    white-space: nowrap;
  }

  .ellipsis {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .labels {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-6);
  }

  .dot {
    width: 8px;
    height: 8px;
    background: var(--tone);
  }

  .remove {
    display: grid;
    place-items: center;
    margin-right: calc(var(--space-2) * -1);
    padding: 0;
    border: 0;
    background: none;
    color: var(--grey);
    cursor: pointer;
  }

  .remove:hover {
    color: var(--red);
  }
</style>
