<script lang="ts">
import { ContextMenu } from 'bits-ui';
import { workItems } from '../adapters/index.ts';
import Icon from '../components/Icon.svelte';
import { navHistory } from '../shell/nav-history.svelte.ts';
import { pageLook } from './page-icon.ts';
import StateGlyph from './work/StateGlyph.svelte';
import { KIND_COLOR, KIND_LABEL, STATE_LABEL } from './work/work-tone.ts';

/** Back within one project; a right click lists where the owner was, as a browser's does. */
let { projectId }: { projectId: string } = $props();

const behind = $derived(navHistory.behind(projectId));

/** The work item a visit opened, for its chips in the list. */
function itemOf(path: string) {
  const [, , , kind, id = ''] = path.split('/');

  return kind === 'w'
    ? workItems.list(projectId).find((w) => w.id === decodeURIComponent(id))
    : undefined;
}
</script>

<ContextMenu.Root>
  <ContextMenu.Trigger>
    {#snippet child({ props })}
      <button
        {...props}
        type="button"
        class="step"
        aria-label="Go back"
        title="Go back · right click for history"
        disabled={behind.length === 0}
        onclick={() => navHistory.back(projectId)}><Icon name="chevron-left" /></button
      >
    {/snippet}
  </ContextMenu.Trigger>
  <ContextMenu.Portal>
    <ContextMenu.Content class="dune-menu">
      {#each behind as visit (visit.index)}
        <ContextMenu.Item class="dune-menu-item" onSelect={() => navHistory.go(visit)}>
          <Icon name={pageLook(visit.path).icon} /><span class="visit">{pageLook(visit.path).label ?? visit.label}</span>
          {#each [itemOf(visit.path)] as item (item?.id)}
            {#if item}
              <span class="chips">
                <span class="chip"><StateGlyph state={item.state} />{STATE_LABEL[item.state]}</span>
                <span class="chip" style:--kind={KIND_COLOR[item.kind]}><span class="dot"></span>{KIND_LABEL[item.kind]}</span>
                {#each item.labels.slice(0, 2) as label (label)}<span class="chip">{label}</span>{/each}
              </span>
            {/if}
          {/each}
        </ContextMenu.Item>
      {:else}
        <p class="no-history">Nothing behind in this project</p>
      {/each}
    </ContextMenu.Content>
  </ContextMenu.Portal>
</ContextMenu.Root>

<style>
  .step {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--fg-bright);
    cursor: pointer;
  }

  .step:disabled {
    color: var(--grey);
    cursor: default;
  }

  .step:hover:not(:disabled) {
    background: var(--bg1);
  }

  .visit {
    max-width: 280px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chips {
    display: inline-flex;
    gap: var(--space-2);
    margin-left: var(--space-3);
    font-size: var(--text-tiny);
  }

  .chip {
    gap: var(--space-2);
    white-space: nowrap;
  }

  .dot {
    width: 6px;
    height: 6px;
    background: var(--kind);
  }

  .no-history {
    padding: var(--space-3) var(--space-4);
    color: var(--grey);
  }
</style>
