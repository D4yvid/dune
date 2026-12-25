<script lang="ts">
import type { Agent } from '../proto/Agent.ts';
import type { Machine } from '../proto/Machine.ts';
import Avatar from './Avatar.svelte';
import StatBar from './StatBar.svelte';
import StatusSquare from './StatusSquare.svelte';

let { machine, users }: { machine: Machine; users: Agent[] } = $props();
</script>

<div class="row side-card">
  <StatusSquare status={users.length > 0 ? 'working' : 'idle'} size={10} />
  <div class="text">
    <span class="name">{machine.name}</span>
    {#if users.length === 0}
      <span class="idle">idle</span>
    {:else if machine.usage}
      <span class="stats">
        <StatBar value={machine.usage.cpu_pct} tone="cpu" compact size="small" />
        <StatBar value={machine.usage.mem_pct} tone="mem" compact size="small" />
        <StatBar value={machine.usage.disk_pct} tone="disk" compact size="small" />
      </span>
    {/if}
  </div>
  <span class="users">
    {#each users as user (user.name)}<Avatar name={user.name} src={user.picture} size={24} />{/each}
  </span>
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }

  .idle {
    color: var(--grey-dim);
    font-size: var(--text-small);
  }

  .text {
    display: grid;
    flex: 1;
    min-width: 0;
  }

  .name {
    color: var(--fg-bright);
  }

  .stats {
    display: flex;
    gap: var(--space-4);
  }

  .users {
    display: flex;
    gap: var(--space-2);
  }
</style>
