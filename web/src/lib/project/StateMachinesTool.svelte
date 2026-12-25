<script lang="ts">
import { page } from '$app/state';
import type { StateMachine } from '../adapters/state-machines.ts';
import EntitySelect from '../components/EntitySelect.svelte';
import Icon from '../components/Icon.svelte';
import PaneHeader from '../components/PaneHeader.svelte';
import MachineList from './MachineList.svelte';
import { machineParams, setMachineParams } from './machine-url.ts';
import { ROLE_LABEL, type StateRole } from './machine-tone.ts';
import StateMachineFlow from './StateMachineFlow.svelte';

/** Every machine as a list; `?m=` opens one, drawn large, with its doc in the side column. */
let { machines }: { machines: StateMachine[] } = $props();

const params = $derived(machineParams());
const machine = $derived(machines.find((m) => m.id === params.machine));
const options = $derived(
  machines.map((m) => ({
    value: m.id,
    title: m.name,
    subtitle: `${m.typeName} · ${m.states.length} states`,
    icon: 'algorithm' as const,
  })),
);
const ROLES: StateRole[] = ['initial', 'state', 'done', 'failed'];
const listHref = $derived(page.url.pathname);
const machineHref = (m: StateMachine) => `${page.url.pathname}?m=${encodeURIComponent(m.id)}`;
</script>

{#if machine}
  <PaneHeader icon="algorithm" title={machine.name} meta="{machine.typeName} · {machine.file}:{machine.line}">
    {#snippet trailing()}
      <span class="tools">
        <a class="back" href={listHref}><Icon name="chevron-left" /> All machines</a>
        <EntitySelect
          label="State machine"
          hideLabel
          {options}
          value={machine.id}
          onchange={(id) => setMachineParams({ machine: id, state: '' })}
        />
      </span>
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
  <MachineList {machines} href={machineHref} />
{/if}

<style>
  .tools {
    display: flex;
    align-items: center;
    gap: var(--space-6);
  }

  .back {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--grey);
    text-decoration: none;
    white-space: nowrap;
  }

  .back:hover {
    color: var(--fg-bright);
  }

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
</style>
