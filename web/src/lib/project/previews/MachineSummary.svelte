<script lang="ts">
import type { StateMachine } from '../../adapters/state-machines.ts';

/** A state machine at a glance: what it tracks, its states in order, the initial one first. */
let { machine }: { machine: StateMachine } = $props();
</script>

<p class="about">{machine.description}</p>
<p class="facts">{machine.states.length} states · {machine.transitions.length} moves · {machine.file}</p>
<ul class="states">
  {#each machine.states as state (state.name)}
    <li class={['state', { initial: state.name === machine.initial, final: state.final, failure: state.failure }]}>{state.name}</li>
  {/each}
</ul>

<style>
  p {
    margin: 0;
  }

  .about {
    color: var(--fg);
  }

  .facts {
    color: var(--grey);
  }

  .states {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .state {
    padding: 0 var(--space-3);
    border: 1px solid var(--bg3);
    color: var(--fg);
  }

  .initial {
    border-color: var(--aqua);
  }

  .final {
    color: var(--green);
  }

  .failure {
    color: var(--red);
  }
</style>
