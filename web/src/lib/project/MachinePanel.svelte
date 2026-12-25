<script lang="ts">
import { workspace } from '../adapters/index.ts';
import PanelSection from '../components/PanelSection.svelte';
import { tokenize } from './machine-definition.ts';
import { ROLE_LABEL, stateRole } from './machine-tone.ts';
import { machineParams, setMachineParams } from './machine-url.ts';

/** Beside the flow: the machine as declared in the code, and its states; a state lights up in both. */
let { projectId }: { projectId: string } = $props();

const params = $derived(machineParams());
const machines = $derived(workspace.stateMachines(projectId));
const machine = $derived(machines.find((m) => m.id === params.machine) ?? machines[0]);
const names = $derived(new Set(machine?.states.map((s) => s.name) ?? []));
const lines = $derived(
  machine ? machine.definition.split('\n').map((l) => tokenize(l, names)) : [],
);
const into = (name: string) =>
  machine?.states.filter((s) => s.next.includes(name)).map((s) => s.name) ?? [];
</script>

{#if machine}
  <div class="machine">
    <PanelSection title="Definition">
      <pre class="code"><code
          >{#each lines as tokens, i (i)}<span class="ln"
              >{#each tokens as t, j (j)}<span
                  class={['tok', `t-${t.kind}`, { lit: t.kind === 'state' && t.text === params.state }]}>{t.text}</span
                >{/each}</span
            >
{/each}</code
        ></pre>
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
              <dl class="moves">
                <dt>from</dt>
                <dd>{into(s.name).join(', ') || '—'}</dd>
                <dt>to</dt>
                <dd>{s.next.join(', ') || 'nothing: it ends here'}</dd>
              </dl>
            {/if}
          </li>
        {/each}
      </ul>
    </PanelSection>
  </div>
{/if}

<style>
  .machine {
    padding-bottom: var(--space-6);
  }

  .code {
    margin: 0 var(--space-6);
    padding: var(--space-4) var(--space-5);
    overflow-x: auto;
    border: 1px solid var(--bg3);
    background: var(--bg0);
    font: inherit;
    white-space: pre;
  }

  .ln {
    display: block;
  }

  .t-keyword {
    color: var(--red);
  }

  .t-type {
    color: var(--yellow);
  }

  .t-state {
    color: var(--aqua);
  }

  .t-terminal {
    color: var(--purple);
  }

  .t-punct {
    color: var(--grey);
  }

  .t-text {
    color: var(--fg);
  }

  .tok.lit {
    background: var(--bg-purple);
    color: var(--fg-bright);
  }

  .states {
    margin: 0;
    padding: 0;
    list-style: none;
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

  .moves {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: var(--space-1) var(--space-4);
    margin: 0;
    padding: var(--space-2) var(--space-6) var(--space-3) calc(var(--space-6) + 10px + var(--icon-gap));
  }

  dt {
    color: var(--grey-dim);
  }

  dd {
    margin: 0;
    color: var(--fg);
  }
</style>
