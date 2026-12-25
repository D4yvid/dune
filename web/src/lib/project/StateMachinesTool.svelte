<script lang="ts">
import type { StateMachine } from '../adapters/state-machines.ts';
import EntitySelect from '../components/EntitySelect.svelte';
import PaneHeader from '../components/PaneHeader.svelte';
import { machineParams, setMachineParams } from './machine-url.ts';
import { ROLE_LABEL, type StateRole } from './machine-tone.ts';
import StateMachineFlow from './StateMachineFlow.svelte';

/** One machine at a time, drawn large; the side column holds its definition. */
let { machines }: { machines: StateMachine[] } = $props();

const params = $derived(machineParams());
const machine = $derived(machines.find((m) => m.id === params.machine) ?? machines[0]);
const options = $derived(
  machines.map((m) => ({
    value: m.id,
    title: `${m.owner}.${m.field}`,
    subtitle: `${m.typeName} · ${m.states.length} states`,
    icon: 'algorithm' as const,
  })),
);
const ROLES: StateRole[] = ['initial', 'state', 'done', 'failed'];
</script>

{#if machine}
  <PaneHeader icon="algorithm" title="{machine.owner}.{machine.field}" meta="{machine.typeName} · {machine.file}:{machine.line}">
    {#snippet trailing()}
      <EntitySelect
        label="State machine"
        hideLabel
        {options}
        value={machine.id}
        onchange={(id) => setMachineParams({ machine: id, state: '' })}
      />
    {/snippet}
  </PaneHeader>
  <div class="canvas">
    {#key machine.id}
      <StateMachineFlow
        {machine}
        bind:selected={() => params.state, (state) => setMachineParams({ state })}
      />
    {/key}
    <ul class="legend" aria-label="Legend">
      {#each ROLES as role (role)}<li class="role-tone" data-role={role}><span class="swatch"></span>{ROLE_LABEL[role]}</li>{/each}
    </ul>
  </div>
{:else}
  <PaneHeader icon="algorithm" title="State machines" />
  <p class="empty">No state machines found in the code yet.</p>
{/if}

<style>
  .canvas {
    position: relative;
    flex: 1;
    min-height: 0;
  }

  .legend {
    position: absolute;
    top: var(--space-5);
    left: var(--space-5);
    display: flex;
    gap: var(--space-5);
    margin: 0;
    padding: var(--space-2) var(--space-4);
    border: 1px solid var(--bg3);
    background: var(--bg0);
    color: var(--grey);
    list-style: none;
  }

  .legend li {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }

  .swatch {
    width: 10px;
    height: 10px;
    border: 2px solid var(--tone);
  }





  .empty {
    padding: var(--space-6) var(--space-7);
    color: var(--grey-dim);
  }
</style>
