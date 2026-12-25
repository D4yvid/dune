<script lang="ts">
import { workspace } from '../adapters/index.ts';
import { dependsOn, type StateMachine, usedBy } from '../adapters/state-machines.ts';
import Icon from '../components/Icon.svelte';
import MachineChip from './MachineChip.svelte';
import MachineStates from './MachineStates.svelte';
import { KIND_COLOR, KIND_ICON } from './symbol-tree.ts';

/** A state machine doc, read as a page: where it lives in the code, its states by role, every move and what it leans on. */
let { projectId, machine }: { projectId: string; machine: StateMachine } = $props();

const ownerKind = $derived(
  workspace.symbols(projectId).find((s) => s.name === machine.owner)?.kind ?? 'struct',
);
const goTo = $derived(
  `/p/${projectId}/t/source?file=${encodeURIComponent(machine.file)}${machine.line ? `#L${machine.line}` : ''}`,
);
const needs = $derived(dependsOn(machine));
const users = $derived(usedBy(machine, workspace.stateMachines(projectId)));
</script>

<article class="machine-doc">
  <header class="decl">
    <div class="top">
      <div class="sig">
        <span class="part" style:--kind={KIND_COLOR[ownerKind]}><Icon name={KIND_ICON[ownerKind]} />{machine.owner}</span>
        <span class="dot">.</span>
        <span class="part" style:--kind={KIND_COLOR.field}><Icon name={KIND_ICON.field} />{machine.field}</span>
        <span class="dot">:</span>
        <span class="part" style:--kind={KIND_COLOR.enum}><Icon name={KIND_ICON.enum} />{machine.typeName}</span>
      </div>
      <a class="action-button" href={goTo}><Icon name="code" /> Go to code</a>
    </div>
    <span class="file">{machine.file}{machine.line ? `:${machine.line}` : ''}</span>
    {#if machine.description}<p class="desc">{machine.description}</p>{/if}
    <p class="facts">
      {machine.states.length} states · {machine.transitions.length} transitions · starts in
      <span class="role-tone start" data-role="initial">{machine.initial}</span>
    </p>
  </header>

  {#if machine.problems.length}
    <section class="problems" aria-label="Problems">
      {#each machine.problems as p, i (i)}<p>{p}</p>{/each}
    </section>
  {/if}

  <MachineStates {projectId} {machine} />

  {#if needs.length || users.length}
    <section class="links">
      {#if needs.length}
        <div><h2>Depends on</h2><p class="chips">{#each needs as n (n)}<MachineChip {projectId} name={n} />{/each}</p></div>
      {/if}
      {#if users.length}
        <div><h2>Used by</h2><p class="chips">{#each users as u (u.id)}<MachineChip {projectId} name={u.name} />{/each}</p></div>
      {/if}
    </section>
  {/if}
</article>

<style>
  .machine-doc {
    display: grid;
    gap: var(--space-7);
    max-width: 960px;
  }

  .decl {
    display: grid;
    gap: var(--space-4);
    padding-bottom: var(--space-7);
    border-bottom: 1px solid var(--bg3);
  }

  .top {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4) var(--space-6);
  }

  .sig {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    color: var(--fg-bright);
  }

  .part {
    display: inline-flex;
    align-items: center;
    gap: var(--space-3);
  }

  .part :global(.icon) {
    color: var(--kind);
  }

  .dot,
  .file,
  .facts {
    color: var(--grey);
  }

  .desc,
  .facts,
  .chips,
  .problems p {
    margin: 0;
  }

  .start {
    color: var(--tone);
  }

  .problems {
    padding: var(--space-4) var(--space-6);
    border: 1px solid var(--red);
    color: var(--red);
  }

  h2 {
    margin: 0 0 var(--space-5);
    color: var(--grey);
    font-size: inherit;
    font-weight: normal;
    text-transform: uppercase;
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2) var(--space-3);
  }

  .links {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-7) calc(var(--space-7) * 3);
    padding-top: var(--space-7);
    border-top: 1px solid var(--bg3);
  }
</style>
