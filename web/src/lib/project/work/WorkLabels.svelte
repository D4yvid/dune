<script lang="ts">
import type { WorkItemEntry } from '../../adapters/work-items.ts';
import { workspace } from '../../adapters/index.ts';
import Icon from '../../components/Icon.svelte';
import type { IconName } from '../../icons/paths.ts';
import WorkField from './WorkField.svelte';
import { KIND_COLOR, KIND_LABEL } from './work-tone.ts';

/** The item's team and kind as small chips, and what it waits on. */
let { item }: { item: WorkItemEntry } = $props();

const team = $derived(workspace.teams(item.project_id).find((t) => t.id === item.team_id));
</script>

{#if item.depends_on.length}
  <span class="chip blocked" title="Waits on {item.depends_on.join(', ')}"><Icon name="git-merge" size={14} />{item.depends_on.join(', ')}</span>
{/if}
{#if team}<WorkField {item} field="team"><span class="chip"><Icon name={team.icon as IconName} size={14} />{team.name}</span></WorkField>{/if}
<WorkField {item} field="kind"><span class="chip" style:--kind={KIND_COLOR[item.kind]}><span class="dot"></span>{KIND_LABEL[item.kind]}</span></WorkField>

<style>
  .chip {
    gap: var(--space-3);
    white-space: nowrap;
  }

  :global(.work-field:hover) .chip {
    border-color: var(--purple);
  }

  .dot {
    width: 8px;
    height: 8px;
    background: var(--kind);
  }

  .blocked {
    color: var(--red);
  }
</style>
