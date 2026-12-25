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
import { KIND_COLOR, KIND_LABEL, PRIORITY_LABEL, STATE_LABEL, STATES } from './work-tone.ts';

/** Beside an open work item: its properties (the state can change here), labels and the items around it. */
let { projectId, itemId }: { projectId: string; itemId: string } = $props();

const version = workVersion();
const items = $derived.by(() => {
  void version.value;

  return workItems.list(projectId);
});
const item = $derived(items.find((w) => w.id === itemId));
const team = $derived(workspace.teams(projectId).find((t) => t.id === item?.team_id));
const agent = $derived(workspace.agents(projectId).find((a) => a.name === item?.assignee));
const waitsOn = $derived(items.filter((w) => item?.depends_on.includes(w.id)));
const blocks = $derived(items.filter((w) => w.depends_on.includes(itemId)));
</script>

{#snippet related(list: typeof items)}
  {#each list as w (w.id)}
    <a class="row link" href="/p/{projectId}/w/{w.id}"><StateGlyph state={w.state} /><span class="id">{w.id}</span><span class="ellipsis">{w.title}</span></a>
  {/each}
{/snippet}

{#if item}
  <div class="panel">
    <PanelSection title="Properties">
      <div class="row">
        <StateGlyph state={item.state} />
        <span class="grow"
          ><Select
            label="State"
            hideLabel
            options={STATES.map((st) => ({ value: st, label: STATE_LABEL[st] }))}
            value={item.state}
            onchange={(next) => workItems.move(itemId, next as WorkItemState)}
          /></span
        >
      </div>
      {#if team}<p class="row"><Icon name={team.icon as IconName} />{team.name}</p>{/if}
      <p class="row"><PriorityGlyph priority={item.priority} />{PRIORITY_LABEL[item.priority] ?? PRIORITY_LABEL[0]}</p>
      <p class="row">
        {#if item.assignee}<Avatar name={item.assignee} src={agent?.picture ?? null} size={18} />{item.assignee}{#if agent}<span class="dim">{agent.role}</span>{/if}
        {:else}<Icon name="user" /><span class="dim">Unassigned</span>{/if}
      </p>
      <p class="row"><Icon name="user" /><span class="dim">Created by</span> {item.creator}</p>
    </PanelSection>

    <PanelSection title="Labels">
      <p class="row"><span class="chip" style:--kind={KIND_COLOR[item.kind]}><span class="dot"></span>{KIND_LABEL[item.kind]}</span>
        {#if item.severity}<span class="chip sev">severity {item.severity}</span>{/if}</p>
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

  .link:hover {
    background: var(--bg1);
  }

  .grow {
    flex: 1;
  }

  .dim,
  .id {
    color: var(--grey);
  }

  .ellipsis {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dot {
    width: 8px;
    height: 8px;
    background: var(--kind);
  }

  .sev {
    color: var(--orange);
  }
</style>
