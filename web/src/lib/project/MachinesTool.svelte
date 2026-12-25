<script lang="ts">
import MachineRow from '../components/MachineRow.svelte';
import StatusSquare from '../components/StatusSquare.svelte';
import type { Agent } from '../proto/Agent.ts';
import type { Machine } from '../proto/Machine.ts';

let { machines, agents }: { machines: Machine[]; agents: Agent[] } = $props();

const usersOf = (machine: Machine) => agents.filter((a) => machine.used_by.includes(a.name));
</script>

<div class="machines">
  {#each machines as machine (machine.id)}
    {#if machine.online && machine.usage}
      <MachineRow {machine} users={usersOf(machine)} />
    {:else}
      <div class="idle">
        <StatusSquare status="offline" size={10} />
        <span class="name">{machine.name}</span>
        <span>idle</span>
      </div>
    {/if}
  {/each}
</div>

<style>
  .machines {
    padding: var(--space-5) 0;
  }

  .idle {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    padding: var(--space-2) var(--space-6);
    color: var(--grey-dim);
  }

  .name {
    color: var(--grey);
  }
</style>
