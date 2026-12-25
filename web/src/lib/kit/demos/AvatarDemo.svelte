<script lang="ts">
import Avatar from '../../components/Avatar.svelte';
import StatusSquare from '../../components/StatusSquare.svelte';
import KitSection from '../KitSection.svelte';
import { agents } from '../sample.ts';

const statuses = ['working', 'idle', 'waiting_owner', 'error', 'offline'] as const;
const sizes = [14, 22, 28, 36, 44] as const;
</script>

<KitSection title="StatusSquare">
  <div class="row">
    {#each statuses as status (status)}
      <span class="pair"><StatusSquare {status} size={10} /> {status}</span>
    {/each}
  </div>
</KitSection>

<KitSection title="Avatar">
  <div class="grid">
    {#each agents as agent (agent.name)}
      <div class="agent">
        {#each sizes as size (size)}
          <Avatar name={agent.name} {size} />
        {/each}
        <Avatar name={agent.name} size={28} status={agent.status} />
        <span class="name">{agent.name}</span>
      </div>
    {/each}
    <div class="agent">
      <Avatar name="Broken" src="/missing.png" size={36} status="offline" />
      <span class="name">picture failed → identicon</span>
    </div>
  </div>
</KitSection>

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-7);
  }

  .pair {
    display: inline-flex;
    align-items: center;
    gap: var(--space-3);
    font-size: var(--text-small);
  }

  .grid {
    display: grid;
    gap: var(--space-4);
  }

  .agent {
    display: flex;
    align-items: center;
    gap: var(--space-5);
  }

  .name {
    font-size: var(--text-small);
    color: var(--fg-bright);
  }
</style>
