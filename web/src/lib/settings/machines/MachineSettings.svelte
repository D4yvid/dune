<script lang="ts">
import type { Snippet } from 'svelte';
import { onMount } from 'svelte';
import { machineSettings, workspace } from '../../adapters/index.ts';
import type { MachineSettings } from '../../adapters/machine-settings.ts';
import Icon from '../../components/Icon.svelte';
import SettingRow from '../../components/SettingRow.svelte';
import SettingsHeader from '../../components/SettingsHeader.svelte';
import SettingsSection from '../../components/SettingsSection.svelte';
import TextInput from '../../components/TextInput.svelte';
import Toggle from '../../components/Toggle.svelte';
import MachineKindRows from './MachineKindRows.svelte';
import MachineUses from './MachineUses.svelte';

/**
 * One machine's own settings, the same from the global settings and from a project's (a machine
 * belongs to dune, not to a project). `actions` adds the page's own (Remove from project);
 * `agents` lists who may use a node, in a project.
 */
let { id, actions, agents }: { id: string; actions?: Snippet; agents?: string[] } = $props();

let revision = $state(0);

onMount(() => machineSettings.subscribe(() => revision++));

const machine = $derived(workspace.machines().find((m) => m.id === id));
const m = $derived.by(() => {
  void revision;

  return machineSettings.get(id);
});
const set = <K extends keyof MachineSettings>(key: K, value: MachineSettings[K]) =>
  machineSettings.set(id, key, value);
const rename = (next: string) => {
  if (next === '') return 'Give it a name.';

  if (
    workspace
      .machines()
      .some((x) => x.id !== id && (machineSettings.get(x.id).name ?? x.name) === next)
  )
    return `Another machine is called ${next}.`;

  set('name', next);

  return null;
};
</script>

{#if machine}
  <SettingsHeader name={m.name ?? machine.name} subtitle="{machine.kind === 'ssh' ? 'SSH only' : 'node'} · {machine.online ? 'online' : 'offline'}" onrename={rename} {actions}>
    {#snippet picture()}<span class={['glyph', { on: machine.online }]}><Icon name={machine.kind === 'ssh' ? 'terminal' : 'server'} size="large" /></span>{/snippet}
  </SettingsHeader>

  <SettingsSection title="Machine" />
  <SettingRow label="What it is for" description="A line agents read before they pick it." stacked>
    <TextInput label="What it is for" hideLabel placeholder="Builds and Android emulators" value={m.purpose ?? ''} onchange={(e) => set('purpose', e.currentTarget.value)} />
  </SettingRow>
  <SettingRow label="Enabled" description="Off, no agent uses it, in any project." compact>
    <Toggle label="Enabled" checked={m.enabled} onchange={(v) => set('enabled', v)} />
  </SettingRow>
  <SettingRow label="Status" compact><span class={machine.online ? 'ok' : 'dim'}>{machine.online ? 'online' : 'offline'}</span></SettingRow>
  <SettingRow label="Kind" compact><span>{machine.kind === 'ssh' ? 'SSH only' : 'node'}</span></SettingRow>
  <SettingRow label="Version" compact><span class="dim">{machine.version ?? 'none (nothing installed)'}</span></SettingRow>
  {#if machine.usage}
    <SettingRow label="Use now" compact>
      <span>CPU {machine.usage.cpu_pct}% · memory {machine.usage.mem_pct}% · disk {machine.usage.disk_pct}%</span>
    </SettingRow>
  {/if}

  <MachineKindRows {id} kind={machine.kind} {m} {set} {agents} />

  <SettingsSection title="Used by" />
  <MachineUses {id} />
{:else}
  <p class="dim">No such machine.</p>
{/if}

<style>
  .glyph {
    display: grid;
    place-items: center;
    width: 48px;
    height: 48px;
    background: var(--bg1);
    color: var(--grey);
  }

  .glyph.on {
    color: var(--green);
  }

  .ok {
    color: var(--green);
  }

  .dim {
    color: var(--grey);
  }
</style>
