<script lang="ts">
import type { StateMachine } from '../adapters/workspace.ts';

let { machines }: { machines: StateMachine[] } = $props();
</script>

<div class="machines">
  {#each machines as machine (machine.id)}
    <section class="machine side-card" aria-label={machine.name}>
      <h2 class="name">{machine.name}</h2>
      <p class="file">{machine.file}</p>
      <ol class="states">
        {#each machine.states as state (state)}<li class="state">{state}</li>{/each}
      </ol>
      <ul class="transitions">
        {#each machine.transitions as t, i (i)}
          <li><span class="from">{t.from}</span> → <span class="to">{t.to}</span> <span class="on">on {t.on}</span></li>
        {/each}
      </ul>
    </section>
  {:else}
    <p class="empty">No state machines found yet.</p>
  {/each}
</div>

<style>
  .machines {
    display: grid;
    gap: var(--space-5);
    max-width: 760px;
    padding: var(--space-5) 0;
  }

  .machine {
    display: grid;
    gap: var(--space-3);
  }

  .name {
    color: var(--fg-bright);
  }

  .file,
  .on {
    color: var(--grey-dim);
  }

  .states {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-4);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .state {
    padding: var(--space-2) var(--space-4);
    border: 1px solid var(--purple);
    background: var(--bg-purple);
    color: var(--fg-bright);
  }

  .transitions {
    display: grid;
    gap: var(--space-1);
    margin: 0;
    padding: 0;
    list-style: none;
    color: var(--fg);
  }

  .from,
  .to {
    color: var(--purple);
  }

  .empty {
    padding: var(--space-6);
    color: var(--grey-dim);
  }
</style>
