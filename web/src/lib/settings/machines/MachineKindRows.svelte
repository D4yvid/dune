<script lang="ts">
import type { MachineSettings } from '../../adapters/machine-settings.ts';
import type { MachineKind } from '../../proto/MachineKind.ts';
import Button from '../../components/Button.svelte';
import Checkbox from '../../components/Checkbox.svelte';
import Icon from '../../components/Icon.svelte';
import SettingRow from '../../components/SettingRow.svelte';
import SettingsSection from '../../components/SettingsSection.svelte';
import Toggle from '../../components/Toggle.svelte';

/** What only an SSH target or only a node has. */
let {
  id,
  kind,
  m,
  set,
  agents,
}: {
  id: string;
  kind: MachineKind;
  m: MachineSettings;
  set: <K extends keyof MachineSettings>(key: K, value: MachineSettings[K]) => void;
  /** A project's agents, to choose who may use a node; absent in the global settings. */
  agents?: string[];
} = $props();

let synced = $state<'idle' | 'syncing' | 'done'>('idle');
let uninstalling = $state(false);
const allows = (agent: string) => m.agents.length === 0 || m.agents.includes(agent);
const allow = (agent: string, on: boolean) => {
  const now = m.agents.length === 0 ? (agents ?? []) : m.agents;
  const next = on ? [...new Set([...now, agent])] : now.filter((a) => a !== agent);

  set('agents', agents && next.length === agents.length ? [] : next);
};
const sync = () => {
  synced = 'syncing';
  setTimeout(() => (synced = 'done'), 1500);
};
</script>

{#if kind === 'ssh'}
  <SettingsSection title="SSH" />
  <SettingRow label="Keep a session open" description="One SSH connection stays up, so commands start at once." compact>
    <Toggle label="Keep a session open" checked={m.keepSession} onchange={(v) => set('keepSession', v)} />
  </SettingRow>
  <SettingRow label="Resize the terminal with the viewer" description="The remote terminal follows your screen's size." compact>
    <Toggle label="Resize the terminal with the viewer" checked={m.autoResize} onchange={(v) => set('autoResize', v)} />
  </SettingRow>
  <SettingRow label="Full terminal (PTY)" description="Off for remotes that only print logs." compact>
    <Toggle label="Full terminal (PTY)" checked={m.pty} onchange={(v) => set('pty', v)} />
  </SettingRow>
{:else}
  <SettingsSection title="Node" />
  <SettingRow label="Keep a session open" description="Its connection never sits idle long enough to be dropped." compact>
    <Toggle label="Keep a session open" checked={m.keepSession} onchange={(v) => set('keepSession', v)} />
  </SettingRow>
  <SettingRow label="Sync packages" description="Rarely needed: a package added to a project already installs on every node." compact>
    <Button disabled={synced === 'syncing'} onclick={sync}>
      <Icon name={synced === 'done' ? 'check' : 'reload'} />{synced === 'syncing' ? 'Syncing…' : synced === 'done' ? 'In sync' : 'Sync now'}
    </Button>
  </SettingRow>
  {#if agents}
    <SettingRow label="Agents that may use it" description="In this project; all of them unless you narrow it." stacked>
      <div class="agents">
        {#each agents as agent (agent)}
          <Checkbox label={agent} checked={allows(agent)} onchange={(on) => allow(agent, on)} />
        {/each}
      </div>
    </SettingRow>
  {/if}
  {#if id !== 'devbox'}
    <SettingRow label="Uninstall the node" description="Removes dune node from the machine and the machine from dune." compact>
      {#if uninstalling}
        <Button onclick={() => (uninstalling = false)}>Keep</Button>
        <Button variant="danger"><Icon name="trash" />Uninstall</Button>
      {:else}
        <Button variant="danger" onclick={() => (uninstalling = true)}><Icon name="trash" />Uninstall</Button>
      {/if}
    </SettingRow>
  {/if}
{/if}

<style>
  .agents {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3) var(--space-6);
  }
</style>
