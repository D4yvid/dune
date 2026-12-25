<script lang="ts">
import { workspace } from '../adapters/index.ts';
import { dependsOn, describeTransition, movesOf, usedBy } from '../adapters/state-machines.ts';
import Icon from '../components/Icon.svelte';
import PanelSection from '../components/PanelSection.svelte';
import { ROLE_LABEL, stateRole } from './machine-tone.ts';
import { machineParams, setMachineParams } from './machine-url.ts';
import CodeView from './source/CodeView.svelte';

/** Beside the flow: the doc the machine is written in, its states, and the machines it leans on. */
let { projectId }: { projectId: string } = $props();

const params = $derived(machineParams());
const machines = $derived(workspace.stateMachines(projectId));
const machine = $derived(machines.find((m) => m.id === params.machine));
const moves = $derived(machine ? movesOf(machine) : []);
const needs = $derived(machine ? dependsOn(machine) : []);
const users = $derived(machine ? usedBy(machine, machines) : []);
const idOf = (name: string) => machines.find((m) => m.name === name)?.id;

/** The doc line that lists the lit state, so the definition lights it too. */
const litLine = $derived.by(() => {
  if (!machine || !params.state) return undefined;

  const index = machine.markdown
    .split('\n')
    .findIndex((l) => new RegExp(`^- \`?${params.state}\\b`).test(l));

  return index >= 0 ? index + 1 : undefined;
});

const unique = (names: string[]) => [...new Set(names)];
const label = (from: string, to: string) =>
  moves
    .filter((mv) => mv.from === from && mv.to === to)
    .map((mv) => describeTransition(mv.transition))
    .join(' / ');
</script>

{#snippet machineLink(name: string)}
  {#if idOf(name)}
    <button type="button" class="ref" onclick={() => setMachineParams({ machine: idOf(name), state: '' })}>
      <Icon name="algorithm" />{name}
    </button>
  {:else}
    <span class="ref missing"><Icon name="algorithm" />{name}</span>
  {/if}
{/snippet}

{#if machine}
  <div class="machine">
    {#if machine.problems.length}
      <PanelSection title="Problems · {machine.problems.length}">
        <ul class="problems">{#each machine.problems as p, i (i)}<li>{p}</li>{/each}</ul>
      </PanelSection>
    {/if}

    <PanelSection title="Definition">
      <div class="definition"><CodeView text={machine.markdown} path="{machine.docId}.md" line={litLine} /></div>
      <a class="doc" href="/p/{projectId}/d/{machine.docId}"><Icon name="file-text" /> Open the doc</a>
    </PanelSection>

    <PanelSection title="States · {machine.states.length}">
      <ul class="states">
        {#each machine.states as s (s.name)}
          <li>
            <button
              type="button"
              class="state role-tone"
              data-role={stateRole(machine, s.name)}
              aria-pressed={params.state === s.name}
              onclick={() => setMachineParams({ state: params.state === s.name ? '' : s.name })}
            >
              <span class="swatch"></span>
              <span class="name">{s.name}</span>
              <span class="role">{ROLE_LABEL[stateRole(machine, s.name)]}</span>
            </button>
            {#if params.state === s.name}
              <div class="detail">
                {#if s.description}<p>{s.description}</p>{/if}
                {#if s.runs}<p class="runs">runs {@render machineLink(s.runs)}</p>{/if}
                <dl class="moves">
                  {#each unique(moves.filter((mv) => mv.to === s.name).map((mv) => mv.from)) as from (from)}
                    <dt>from {from}</dt><dd>{label(from, s.name) || '—'}</dd>
                  {/each}
                  {#each unique(moves.filter((mv) => mv.from === s.name).map((mv) => mv.to)) as to (to)}
                    <dt>to {to}</dt><dd>{label(s.name, to) || '—'}</dd>
                  {/each}
                </dl>
              </div>
            {/if}
          </li>
        {/each}
      </ul>
    </PanelSection>

    {#if needs.length}
      <PanelSection title="Depends on · {needs.length}">
        <ul class="refs">{#each needs as name (name)}<li>{@render machineLink(name)}</li>{/each}</ul>
      </PanelSection>
    {/if}

    {#if users.length}
      <PanelSection title="Used by · {users.length}">
        <ul class="refs">{#each users as u (u.id)}<li>{@render machineLink(u.name)}</li>{/each}</ul>
      </PanelSection>
    {/if}
  </div>
{/if}

<style>
  .machine {
    padding-bottom: var(--space-6);
  }

  .definition {
    display: flex;
    max-height: 22rem;
    margin: 0 var(--space-6);
    overflow: auto;
    border: 1px solid var(--bg3);
  }

  .doc,
  .ref {
    display: inline-flex;
    align-items: center;
    gap: var(--icon-gap);
    color: var(--grey);
    text-decoration: none;
  }

  .doc {
    margin: var(--space-4) var(--space-6) 0;
  }

  .doc:hover,
  .ref:hover {
    color: var(--fg-bright);
  }

  .ref {
    padding: 0;
    border: 0;
    background: none;
    font: inherit;
    cursor: pointer;
  }

  .ref.missing {
    color: var(--red);
    cursor: default;
  }

  .refs,
  .states,
  .problems {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .refs li {
    display: flex;
    align-items: center;
    height: var(--item-height);
    padding: 0 var(--space-6);
  }

  .problems li {
    padding: var(--space-1) var(--space-6);
    color: var(--red);
  }

  .state {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    width: 100%;
    height: var(--item-height);
    padding: 0 var(--space-6);
    border: 0;
    background: none;
    color: var(--fg);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .state:hover {
    background: var(--bg1);
  }

  .state[aria-pressed='true'] {
    background: var(--bg-purple);
    color: var(--fg-bright);
  }

  .swatch {
    flex: none;
    width: 10px;
    height: 10px;
    border: 2px solid var(--tone);
  }

  .name {
    flex: 1;
  }

  .role {
    color: var(--tone);
  }

  .detail {
    padding: var(--space-2) var(--space-6) var(--space-3) calc(var(--space-6) + 10px + var(--icon-gap));
  }

  .detail p {
    margin: 0 0 var(--space-3);
    color: var(--grey);
  }

  .runs {
    display: flex;
    gap: var(--space-3);
  }

  .moves {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: var(--space-1) var(--space-4);
    margin: 0;
  }

  dt {
    color: var(--grey-dim);
  }

  dd {
    margin: 0;
    color: var(--fg);
  }
</style>
