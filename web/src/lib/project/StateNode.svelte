<script lang="ts">
import { Handle, type NodeProps, Position } from '@xyflow/svelte';
import Icon from '../components/Icon.svelte';
import type { IconName } from '../icons/paths.ts';
import { ROLE_LABEL, type StateRole } from './machine-tone.ts';

const ROLE_ICON: Record<StateRole, IconName> = {
  initial: 'play',
  state: 'circle',
  done: 'check',
  failed: 'close',
};

/** A state in the flow: a square box, its role in the rim and a tag under the name. */
let {
  data,
  selected,
}: NodeProps & {
  data: { name: string; role: StateRole; lit: boolean; copy: boolean; runs: string | null };
} = $props();
</script>

<div class="state role-tone" data-role={data.role} data-lit={data.lit || selected} data-copy={data.copy}>
  <Handle type="target" position={Position.Left} />
  <span class="name"><Icon name={data.copy ? 'corner-up-left' : ROLE_ICON[data.role]} />{data.name}</span>
  {#if data.copy}<span class="role">{data.role === 'state' ? 'again' : `again · ${ROLE_LABEL[data.role]}`}</span>
  {:else if data.role !== 'state'}<span class="role">{ROLE_LABEL[data.role]}</span>{/if}
  {#if data.runs && !data.copy}<span class="runs"><Icon name="algorithm" />runs {data.runs}</span>{/if}
  <Handle type="source" position={Position.Right} />
</div>

<style>
  .state {
    display: grid;
    justify-items: center;
    min-width: 132px;
    padding: var(--space-4) var(--space-6);
    border: 2px solid var(--tone);
    background: var(--bg0);
    color: var(--fg-bright);
    font-family: var(--font-mono);
    font-size: var(--text);
  }





  /* An end state draws a second rim inside the first. */
  .state[data-role='done'],
  .state[data-role='failed'] {
    outline: 2px solid var(--tone);
    outline-offset: -6px;
  }

  .name,
  .runs {
    display: inline-flex;
    align-items: center;
    gap: var(--space-3);
  }

  .name :global(.icon) {
    color: var(--tone);
  }

  /* A state drawn again where a move comes back to it: dashed, quieter. */
  .state[data-copy='true'] {
    border-style: dashed;
    outline: none;
    color: var(--fg);
  }

  .state[data-lit='true'] {
    background: var(--bg-purple);
  }

  .role {
    color: var(--tone);
  }

  /* A state that runs a whole machine of its own while it lasts. */
  .runs {
    margin-top: var(--space-2);
    padding-top: var(--space-2);
    border-top: 1px solid var(--bg3);
    color: var(--blue);
  }

  /* Handles only anchor the edges; nobody drags new ones here. */
  .state :global(.svelte-flow__handle) {
    width: 6px;
    min-width: 0;
    height: 6px;
    min-height: 0;
    border: 0;
    border-radius: 0;
    background: var(--tone);
  }
</style>
