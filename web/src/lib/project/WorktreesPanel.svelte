<script lang="ts">
import { workspace } from '../adapters/index.ts';
import Avatar from '../components/Avatar.svelte';
import Icon from '../components/Icon.svelte';
import SectionHeader from '../components/SectionHeader.svelte';

let { projectId }: { projectId: string } = $props();

const worktrees = $derived.by(() => {
  const agents = workspace.agents(projectId);

  return workspace
    .worktrees(projectId)
    .map((tree) => ({ tree, who: agents.find((a) => a.name === tree.agent) }));
});
</script>

<section class="worktrees" aria-label="Who works where">
  <SectionHeader>WHO WORKS WHERE</SectionHeader>
  {#each worktrees as { tree, who } (tree.id)}
    <div class={['tree', 'side-card', { free: !who }]}>
      <span class="branch"><Icon name="git-branch" />{tree.branch}</span>
      {#if who}
        <span class="who">
          <Avatar name={who.name} src={who.picture} size={18} status={who.status} />
          {who.name}{#if tree.machine}<span class="machine">· {tree.machine}</span>{/if}
        </span>
      {:else}
        <span class="who free-label">no agent · checkout</span>
      {/if}
    </div>
  {/each}
</section>

<style>
  .worktrees {
    padding-bottom: var(--space-6);
  }

  .tree {
    display: grid;
    gap: var(--space-2);
  }

  .branch,
  .who {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
  }

  .branch {
    color: var(--fg-bright);
  }

  .who {
    color: var(--fg);
    font-size: var(--text-small);
  }

  .machine,
  .free-label {
    color: var(--grey-dim);
  }

  .free {
    border-color: var(--bg1);
    background: var(--bg-dim);
  }
</style>
