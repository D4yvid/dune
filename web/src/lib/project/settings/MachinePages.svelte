<script lang="ts">
import { workspace } from '../../adapters/index.ts';
import type { ProjectSettings } from '../../adapters/project-settings.ts';
import Button from '../../components/Button.svelte';
import Icon from '../../components/Icon.svelte';
import SettingRow from '../../components/SettingRow.svelte';
import Toggle from '../../components/Toggle.svelte';

/** One machine and whether this project's agents may use it, or how to add one (`id` = `new`). */
let {
  id,
  s,
  put,
}: {
  id: string;
  s: ProjectSettings;
  put: <K extends keyof ProjectSettings>(key: K, value: ProjectSettings[K]) => void;
} = $props();

const machine = $derived(workspace.machines().find((m) => m.id === id));
const allow = (allowed: boolean) =>
  put(
    'blockedMachines',
    allowed ? s.blockedMachines.filter((m) => m !== id) : [...s.blockedMachines, id],
  );
const JOIN = 'curl -fsSL https://dune.local/join | sh -s -- --token <token>';
</script>

{#if id === 'new'}
  <SettingRow label="Run this on the new machine" description="It joins as a node and shows up here once it connects." stacked>
    <pre class="command-block">{JOIN}</pre>
  </SettingRow>
  <SettingRow label="Or over SSH" description="dune reaches the machine itself; nothing to install there." compact>
    <Button><Icon name="server" />Add an SSH machine</Button>
  </SettingRow>
{:else if machine}
  <SettingRow label="Agents may use it" description="Off, this project's agents never run here." compact>
    <Toggle label="Agents may use it" checked={!s.blockedMachines.includes(id)} onchange={allow} />
  </SettingRow>
  <SettingRow label="Status" compact><span class={machine.online ? 'on' : 'off'}>{machine.online ? 'online' : 'offline'}</span></SettingRow>
  <SettingRow label="Kind" compact><span>{machine.kind === 'ssh' ? 'SSH' : 'node'}</span></SettingRow>
  {#if machine.version}<SettingRow label="Version" compact><span>{machine.version}</span></SettingRow>{/if}
  <SettingRow label="Used by" compact><span>{machine.used_by.join(', ') || 'nobody right now'}</span></SettingRow>
{:else}
  <p class="off">No such machine.</p>
{/if}

<style>

  .on {
    color: var(--green);
  }

  .off {
    color: var(--grey);
  }
</style>
