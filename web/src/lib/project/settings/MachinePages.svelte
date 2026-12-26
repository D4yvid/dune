<script lang="ts">
import { goto } from '$app/navigation';
import { machineSettings, workspace } from '../../adapters/index.ts';
import type { ProjectSettings } from '../../adapters/project-settings.ts';
import Button from '../../components/Button.svelte';
import Icon from '../../components/Icon.svelte';
import MachineSettings from '../../settings/machines/MachineSettings.svelte';

/**
 * A project's machines: one of them (dune's own settings for it, plus leaving the project), or
 * `add`: dune's machines the project does not use yet. New machines join dune globally.
 */
let {
  projectId,
  id,
  s,
  put,
}: {
  projectId: string;
  id: string;
  s: ProjectSettings;
  put: <K extends keyof ProjectSettings>(key: K, value: ProjectSettings[K]) => void;
} = $props();

const base = $derived(`/p/${projectId}/settings/machines`);
const others = $derived(workspace.machines().filter((m) => s.blockedMachines.includes(m.id)));
const agents = $derived(workspace.agents(projectId).map((a) => a.name));
const nameOf = (machineId: string, fallback: string) =>
  machineSettings.get(machineId).name ?? fallback;

const join = (machineId: string) => {
  put(
    'blockedMachines',
    s.blockedMachines.filter((m) => m !== machineId),
  );

  void goto(`${base}/${machineId}`);
};

const leave = () => {
  put('blockedMachines', [...s.blockedMachines, id]);
  void goto(base);
};
</script>

{#if id === 'add'}
  <ul class="machines">
    {#each others as m (m.id)}
      <li class="machine">
        <Icon name={m.kind === 'ssh' ? 'terminal' : 'server'} />
        <span class="text"><span class="name">{nameOf(m.id, m.name)}</span><span class="dim">{m.kind === 'ssh' ? 'SSH only' : 'node'} · {m.online ? 'online' : 'offline'}</span></span>
        <Button onclick={() => join(m.id)}><Icon name="plus" />Add to project</Button>
      </li>
    {:else}
      <li class="none">This project already uses every machine in dune.</li>
    {/each}
  </ul>
  <p class="dim more">A new machine joins dune first: <a href="/settings/machines/new">Settings › Machines › Add machine</a>.</p>
{:else}
  <MachineSettings {id} {agents}>
    {#snippet actions()}
      {#if id !== 'devbox'}<Button variant="danger" onclick={leave}><Icon name="close" />Remove from project</Button>{/if}
    {/snippet}
  </MachineSettings>
{/if}

<style>
  .machines {
    display: grid;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .machine {
    display: flex;
    align-items: center;
    gap: var(--space-5);
    min-height: 56px;
    border-bottom: 1px solid var(--bg2);
  }

  .text {
    display: grid;
    flex: 1;
    min-width: 0;
  }

  .name {
    color: var(--fg-bright);
  }

  .dim {
    color: var(--grey);
  }

  .none {
    padding: var(--space-5) 0;
    color: var(--grey-dim);
  }

  .more {
    margin-top: var(--space-6);
  }

  .more a {
    color: var(--purple);
  }
</style>
