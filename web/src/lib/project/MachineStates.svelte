<script lang="ts">
import {
  type Guard,
  movesOf,
  type StateMachine,
  type Trigger,
} from '../adapters/state-machines.ts';
import Icon from '../components/Icon.svelte';
import type { IconName } from '../icons/paths.ts';
import MachineChip from './MachineChip.svelte';
import { ROLE_LABEL, type StateRole, stateRole } from './machine-tone.ts';

/** A machine's states as cards, grouped by role, each with where it goes and why. */
let { projectId, machine }: { projectId: string; machine: StateMachine } = $props();

const GROUPS: { role: StateRole; title: string }[] = [
  { role: 'initial', title: 'Start' },
  { role: 'state', title: 'On the way' },
  { role: 'done', title: 'Final' },
  { role: 'failed', title: 'Failure' },
];
const byRole = (role: StateRole) =>
  machine.states.filter((s) => stateRole(machine, s.name) === role);
const outOf = (name: string) => {
  const moves = movesOf(machine).filter((mv) => mv.from === name);

  return [...new Set(moves.map((mv) => mv.to))].map((to) => ({
    to,
    triggers: moves.filter((mv) => mv.to === to).flatMap((mv) => mv.transition.triggers),
    guards: moves.filter((mv) => mv.to === to).flatMap((mv) => mv.transition.guards),
  }));
};
const TRIGGER_ICON: Record<Trigger['kind'], IconName> = {
  event: 'zap',
  after: 'clock',
  follows: 'algorithm',
};
const triggerText = (t: Trigger) =>
  t.kind === 'event'
    ? t.name
    : t.kind === 'after'
      ? `after ${t.duration}`
      : `${t.machine} becomes ${t.state}`;
const guardText = (g: Guard) => `while ${g.machine} is ${g.state}`;
</script>

{#each GROUPS as group (group.role)}
  {#if byRole(group.role).length}
    <section class="group" aria-label={group.title}>
      <h2 class="role-tone" data-role={group.role}><span class="swatch"></span>{group.title}</h2>
      <div class="cards">
        {#each byRole(group.role) as s (s.name)}
          <div class="card role-tone" data-role={group.role}>
            <div class="card-head">
              <span class="name">{s.name}</span>
              <span class="tag">{ROLE_LABEL[group.role]}</span>
            </div>
            {#if s.description}<p class="quiet">{s.description}</p>{/if}
            {#if s.runs}<p class="runs">runs <MachineChip {projectId} name={s.runs} /></p>{/if}
            {#if outOf(s.name).length}
              <ul class="moves">
                {#each outOf(s.name) as mv (mv.to)}
                  <li>
                    <span class="to role-tone" data-role={stateRole(machine, mv.to)}><Icon name="arrow-right" />{mv.to}</span>
                    <span class="why">
                      {#each mv.triggers as t, i (i)}<span class="chip"><Icon name={TRIGGER_ICON[t.kind]} />{triggerText(t)}</span>{/each}
                      {#each mv.guards as g, i (i)}<span class="chip guard"><Icon name="shield" />{guardText(g)}</span>{/each}
                    </span>
                  </li>
                {/each}
              </ul>
            {:else}
              <p class="quiet">It ends here.</p>
            {/if}
          </div>
        {/each}
      </div>
    </section>
  {/if}
{/each}

<style>
  h2 {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin: 0 0 var(--space-5);
    color: var(--grey);
    font-size: inherit;
    font-weight: normal;
    text-transform: uppercase;
  }

  .swatch {
    width: 10px;
    height: 10px;
    border: 2px solid var(--tone);
  }

  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
    gap: var(--space-6);
  }

  .card {
    display: grid;
    align-content: start;
    gap: var(--space-4);
    padding: var(--space-5) var(--space-6);
    border: 1px solid var(--bg3);
    border-top: 2px solid var(--tone);
    background: var(--bg0);
  }

  .card-head {
    display: flex;
    align-items: baseline;
    gap: var(--space-4);
  }

  .name {
    color: var(--fg-bright);
  }

  .tag {
    margin-left: auto;
    color: var(--tone);
  }

  .quiet,
  .runs {
    margin: 0;
    color: var(--grey);
  }

  .runs {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }

  .moves {
    display: grid;
    gap: var(--space-3);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .moves li {
    display: grid;
    gap: var(--space-2);
  }

  .to {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--tone);
  }

  .why {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2) var(--space-3);
  }

  .guard {
    color: var(--blue);
  }
</style>
