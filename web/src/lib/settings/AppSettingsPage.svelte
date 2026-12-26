<script lang="ts">
import SettingsBody from '../components/SettingsBody.svelte';
import { goto } from '$app/navigation';
import { version } from '$app/env';
import { appearance, auth, setup, workspace } from '../adapters/index.ts';
import type { FontChoice } from '../adapters/appearance.ts';
import Button from '../components/Button.svelte';
import Icon from '../components/Icon.svelte';
import PaneHeader from '../components/PaneHeader.svelte';
import RadioGroup from '../components/RadioGroup.svelte';
import Select from '../components/Select.svelte';
import SettingRow from '../components/SettingRow.svelte';
import Toggle from '../components/Toggle.svelte';
import { setViewportDebug, viewportDebug } from '../pwa/debug.svelte.ts';
import { defaultAgent, pickerAgents } from '../home/agents.ts';
import NotFound from '../shell/NotFound.svelte';
import SettingsIndex from '../components/SettingsIndex.svelte';
import { settingsAt } from './find.ts';
import { appSettingsTree } from './tree.ts';
import AddMachine from './machines/AddMachine.svelte';
import MachineSettings from './machines/MachineSettings.svelte';

let font = $state<FontChoice>(appearance.get().font);
const pickFont = (next: FontChoice) => {
  font = next;
  appearance.set('font', next);
};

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
  <SettingsBody>
      {#if !found.page}
        <SettingsIndex category={found.category} />
      {:else if section === 'account'}
        <SettingRow label="This device" description="Signed in as the owner." compact>
          <Button variant="danger" onclick={signOut}>Sign out</Button>
        </SettingRow>
      {:else if section === 'appearance'}
        <SettingRow label="Theme" description="More themes come later.">
          <Select label="Theme" hideLabel options={[{ value: 'gruvbox', label: 'Gruvbox dark' }]} value="gruvbox" />
        </SettingRow>
        <SettingRow label="Font" description="On this device. Dyslexic uses OpenDyslexic everywhere, code included.">
          <Select
            label="Font"
            hideLabel
            options={[
              { value: 'pixel', label: 'Default (pixelated)' },
              { value: 'dyslexic', label: 'Dyslexic' },
              { value: 'sans', label: 'Sans serif' },
            ]}
            value={font}
            onchange={(v) => {
              if (v === 'pixel' || v === 'dyslexic' || v === 'sans') pickFont(v);
            }}
          />
        </SettingRow>
      {:else if section === 'about'}
        <SettingRow label="dune" description="Your own AI harness." compact><span class="dim">Build {version}</span></SettingRow>
        <SettingRow label="Show the viewport debugger" description="Outlines the screen, safe area and viewports with their sizes, on this device." compact>
          <Toggle label="Show the viewport debugger" checked={viewportDebug.on} onchange={setViewportDebug} />
        </SettingRow>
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
        <SettingRow label="Installed" description="On every machine that runs agents." compact><Icon name="check" /></SettingRow>
        {#if limit}
          <SettingRow label="Session" description="Use of the current window." compact><span>{limit.session.pct}%</span></SettingRow>
        {/if}
      {:else if section === 'tools' && rest === 'languages'}
        <SettingRow label="Languages" description="Toolchains the agents can build with; coming soon." />
      {:else if section === 'machines' && rest === 'new'}
        <AddMachine />
      {:else if section === 'machines' && machine}
        <MachineSettings id={machine.id} />
      {/if}
  </SettingsBody>
{:else}
  <NotFound title="No such settings page" href="/settings" label="All settings" />
{/if}

<style>


  .dim {
    color: var(--grey);
  }

</style>
