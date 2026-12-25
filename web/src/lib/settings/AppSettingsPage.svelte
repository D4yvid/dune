<script lang="ts">
import { goto } from '$app/navigation';
import { version } from '$app/env';
import { auth, setup, workspace } from '../adapters/index.ts';
import Button from '../components/Button.svelte';
import Icon from '../components/Icon.svelte';
import PaneHeader from '../components/PaneHeader.svelte';
import RadioGroup from '../components/RadioGroup.svelte';
import Select from '../components/Select.svelte';
import SettingRow from '../components/SettingRow.svelte';
import { defaultAgent, pickerAgents } from '../home/agents.ts';
import NotFound from '../shell/NotFound.svelte';
import SettingsIndex from '../components/SettingsIndex.svelte';
import { settingsAt } from './find.ts';
import { appSettingsTree } from './tree.ts';

/** One page of the app's settings: a header with its icon, then its rows. */
let { path }: { path: string } = $props();

const found = $derived(settingsAt(appSettingsTree(), `/settings/${path}`));
const [section = '', rest = ''] = $derived(path.split('/'));
const engines = pickerAgents(setup.state().installed);
const engine = $derived(engines.find((e) => e.id === rest));
const machine = $derived(workspace.machines().find((m) => m.id === rest));
const limit = $derived(workspace.limits().find((l) => l.engine === rest));
let chosen = $state(defaultAgent(setup.state()));

function choose(id: string) {
  chosen = id;
  setup.save({ ...setup.state(), defaultAgent: id });
}

async function signOut() {
  await auth.signOut();
  await goto('/login', { replaceState: true });
}
</script>

{#if found}
  <PaneHeader icon={found.page?.icon ?? found.category.icon}
    title={found.page?.title ?? found.category.title}
    meta={found.page ? `${found.category.title} · settings` : 'settings'} />
  <div class="body">
    <div class="rows">
      {#if !found.page}
        <SettingsIndex category={found.category} />
      {:else if section === 'account'}
        <SettingRow label="This device" description="Signed in as the owner.">
          <Button variant="danger" onclick={signOut}>Sign out</Button>
        </SettingRow>
      {:else if section === 'appearance'}
        <SettingRow label="Theme" description="More themes come later.">
          <Select label="Theme" hideLabel options={[{ value: 'gruvbox', label: 'Gruvbox dark' }]} value="gruvbox" />
        </SettingRow>
      {:else if section === 'about'}
        <SettingRow label="dune" description="Your own AI harness."><span class="dim">Build {version}</span></SettingRow>
      {:else if section === 'agents' && rest === 'default'}
        <SettingRow label="Orchestrator engine" description="The orchestrator runs on this agent in every chat." stacked>
          <RadioGroup
            legend="Orchestrator engine"
            choices={engines.map((e) => ({ value: e.id, label: e.name, image: e.logo }))}
            value={chosen}
            onchange={choose}
          />
        </SettingRow>
      {:else if section === 'agents' && engine}
        <SettingRow label="Installed" description="On every machine that runs agents."><Icon name="check" /></SettingRow>
        {#if limit}
          <SettingRow label="Session" description="Use of the current window."><span>{limit.session.pct}%</span></SettingRow>
        {/if}
      {:else if section === 'tools' && rest === 'languages'}
        <SettingRow label="Languages" description="Toolchains the agents can build with; coming soon." />
      {:else if section === 'machines' && rest === 'new'}
        <SettingRow label="Run this on the new machine" description="It joins as a node and shows up here once it connects." stacked>
          <pre class="command-block">curl -fsSL https://dune.local/join | sh -s -- --token &lt;token&gt;</pre>
        </SettingRow>
      {:else if section === 'machines' && machine}
        <SettingRow label="Status"><span class={machine.online ? 'on' : 'dim'}>{machine.online ? 'online' : 'offline'}</span></SettingRow>
        <SettingRow label="Kind"><span>{machine.kind === 'ssh' ? 'SSH' : 'node'}</span></SettingRow>
        <SettingRow label="Remove" description="Agents stop using it in every project."><Button variant="danger">Remove machine</Button></SettingRow>
      {/if}
    </div>
  </div>
{:else}
  <NotFound title="No such settings page" href="/settings" label="All settings" />
{/if}

<style>
  .body {
    flex: 1;
    min-height: 0;
    padding: var(--space-5) var(--space-7) var(--space-8);
    overflow-y: auto;
  }

  .rows {
    display: grid;
    max-width: 760px;
  }

  .dim {
    color: var(--grey);
  }

  .on {
    color: var(--green);
  }

</style>
