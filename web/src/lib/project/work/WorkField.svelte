<script lang="ts">
import { DropdownMenu } from 'bits-ui';
import type { Snippet } from 'svelte';
import type { WorkItemEdit, WorkItemEntry } from '../../adapters/work-items.ts';
import { workItems, workspace } from '../../adapters/index.ts';
import Avatar from '../../components/Avatar.svelte';
import Icon from '../../components/Icon.svelte';
import type { IconName } from '../../icons/paths.ts';
import type { WorkItemKind, WorkItemState } from '../../proto/index.ts';
import PriorityGlyph from './PriorityGlyph.svelte';
import StateGlyph from './StateGlyph.svelte';
import { KIND_COLOR, KIND_LABEL, PRIORITY_LABEL, STATE_LABEL, STATES } from './work-tone.ts';

export type WorkFieldName = 'state' | 'priority' | 'team' | 'kind' | 'assignee';

/** One of an item's fields as it shows in a row or card, and a click on it opens the choices to change it. */
let { item, field, children }: { item: WorkItemEntry; field: WorkFieldName; children: Snippet } =
  $props();

const NOBODY = '';
const agents = $derived(workspace.agents(item.project_id));
const options = $derived.by((): { value: string; label: string }[] => {
  if (field === 'state') return STATES.map((s) => ({ value: s, label: STATE_LABEL[s] }));

  if (field === 'priority')
    return [1, 2, 3, 4, 0].map((p) => ({ value: String(p), label: PRIORITY_LABEL[p] ?? '' }));

  if (field === 'team')
    return workspace.teams(item.project_id).map((t) => ({ value: t.id, label: t.name }));

  if (field === 'kind')
    return Object.entries(KIND_LABEL).map(([value, label]) => ({ value, label }));

  return [
    { value: NOBODY, label: 'Unassigned' },
    ...agents.map((a) => ({ value: a.name, label: a.name })),
  ];
});
const current = $derived(
  {
    state: item.state,
    priority: String(item.priority),
    team: item.team_id ?? '',
    kind: item.kind,
    assignee: item.assignee ?? NOBODY,
  }[field],
);
const TITLE: Record<WorkFieldName, string> = {
  state: 'State',
  priority: 'Priority',
  team: 'Team',
  kind: 'Kind',
  assignee: 'Assigned to',
};

function choose(value: string) {
  const edit: WorkItemEdit =
    field === 'state'
      ? { state: value as WorkItemState }
      : field === 'priority'
        ? { priority: Number(value) }
        : field === 'team'
          ? { team_id: value }
          : field === 'kind'
            ? { kind: value as WorkItemKind }
            : { assignee: value === NOBODY ? null : value };

  workItems.update(item.id, edit);
}

const teamIcon = (id: string) =>
  (workspace.teams(item.project_id).find((t) => t.id === id)?.icon ?? 'users') as IconName;
</script>

<DropdownMenu.Root>
  <DropdownMenu.Trigger class="work-field" aria-label="{TITLE[field]}: {options.find((o) => o.value === current)?.label ?? ''}">
    {@render children()}
  </DropdownMenu.Trigger>
  <DropdownMenu.Portal>
    <DropdownMenu.Content class="dune-menu" align="start" sideOffset={4}>
      <DropdownMenu.RadioGroup value={current} onValueChange={choose}>
        {#each options as option (option.value)}
          <DropdownMenu.RadioItem class="dune-menu-item" value={option.value}>
            {#snippet children({ checked })}
              <span class="lead">
                {#if field === 'state'}<StateGlyph state={option.value as WorkItemState} />
                {:else if field === 'priority'}<PriorityGlyph priority={Number(option.value)} />
                {:else if field === 'team'}<Icon name={teamIcon(option.value)} />
                {:else if field === 'kind'}<span class="dot" style:--tone={KIND_COLOR[option.value as WorkItemKind]}></span>
                {:else if option.value === NOBODY}<Icon name="user" />
                {:else}<Avatar name={option.value} src={agents.find((a) => a.name === option.value)?.picture ?? null} size={18} />{/if}
              </span>
              <span class="label">{option.label}</span>
              {#if checked}<Icon name="check" />{/if}
            {/snippet}
          </DropdownMenu.RadioItem>
        {/each}
      </DropdownMenu.RadioGroup>
    </DropdownMenu.Content>
  </DropdownMenu.Portal>
</DropdownMenu.Root>

<style>
  :global(.work-field) {
    position: relative;
    z-index: 1;
    display: inline-flex;
    flex: none;
    align-items: center;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  :global(.work-field:hover) {
    filter: brightness(1.25);
  }

  .lead {
    display: grid;
    flex: none;
    place-items: center;
    width: 18px;
    height: 18px;
  }

  .label {
    flex: 1;
  }

  .dot {
    width: 8px;
    height: 8px;
    background: var(--tone);
  }
</style>
