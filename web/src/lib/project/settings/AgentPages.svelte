<script lang="ts">
import { goto } from '$app/navigation';
import { agentAdmin, agentNotes, setup, workspace } from '../../adapters/index.ts';
import type { AgentOverride, ProjectSettings } from '../../adapters/project-settings.ts';
import Avatar from '../../components/Avatar.svelte';
import Button from '../../components/Button.svelte';
import Icon from '../../components/Icon.svelte';
import Select from '../../components/Select.svelte';
import SettingsHeader from '../../components/SettingsHeader.svelte';
import SettingsSection from '../../components/SettingsSection.svelte';
import SettingRow from '../../components/SettingRow.svelte';
import Slider from '../../components/Slider.svelte';
import Toggle from '../../components/Toggle.svelte';
import { agentById, pickerAgents } from '../../home/agents.ts';
import { engineId, modelsOf } from '../../settings/engines.ts';
import OrchestratorRows from './OrchestratorRows.svelte';

/** One agent (`name`): what the owner changed about it, links to its memory and instructions. */
let {
  projectId,
  name,
  s,
  put,
}: {
  projectId: string;
  name: string;
  s: ProjectSettings;
  put: <K extends keyof ProjectSettings>(key: K, value: ProjectSettings[K]) => void;
} = $props();

const engines = pickerAgents(setup.state().installed).map((e) => ({ value: e.id, label: e.name }));
const machines = workspace.machines().map((m) => ({ value: m.id, label: m.name }));
const agent = $derived(workspace.agents(projectId).find((a) => a.name === name));
const own = $derived<AgentOverride>(s.agents[name] ?? {});
const engine = $derived(engineId(own.engine ?? agent?.engine ?? ''));
const models = $derived.by(() => {
  const list = modelsOf(engine);
  const current = own.model ?? agent?.model;

  return (
    current && !list.includes(current) && engine === engineId(agent?.engine ?? '')
      ? [current, ...list]
      : list
  ).map((m) => ({ value: m, label: m }));
});
const base = $derived(`/p/${projectId}/settings/agents/${encodeURIComponent(name)}`);
const count = (kind: 'memory' | 'instruction') =>
  agentNotes.list(name, kind).filter((n) => n.projectId === projectId || n.projectId === null)
    .length;
/** A new engine starts on its best model. */
const pickEngine = (next: string) =>
  change({ engine: next, model: modelsOf(next)[0] ?? own.model });
let confirming = $state(false);
const settings = $derived(`/p/${projectId}/settings/agents`);

/** A new name moves its settings, its orchestrator role and the page with it. */
const rename = (next: string) => {
  const error = agentAdmin.rename(projectId, name, next);

  if (error || next === name) return error;

  const { [name]: kept, ...rest } = s.agents;
  put('agents', kept ? { ...rest, [next]: kept } : rest);

  if (s.orchestrator === name) put('orchestrator', next);

  void goto(`${settings}/${encodeURIComponent(next)}`, { replaceState: true });

  return null;
};

const remove = () => {
  agentAdmin.remove(projectId, name);
  void goto(settings);
};

const change = (edit: AgentOverride) => put('agents', { ...s.agents, [name]: { ...own, ...edit } });
</script>

{#snippet logo(id: string)}
  <img class="logo" src={agentById(id)?.logo} alt="" width="18" height="18" />
{/snippet}

{#if agent}
  <SettingsHeader name={agent.name} subtitle={agent.role} onrename={rename}>
    {#snippet picture()}<Avatar name={agent.name} src={agent.picture} size={48} status={agent.status} />{/snippet}
    {#snippet actions()}
      {#if confirming}
        <Button onclick={() => (confirming = false)}>Keep</Button>
        <Button variant="danger" onclick={remove}><Icon name="trash" />Delete {agent.name}</Button>
      {:else}
        <Button variant="danger" disabled={name === s.orchestrator} title={name === s.orchestrator ? 'Pick another orchestrator first' : undefined} onclick={() => (confirming = true)}
          ><Icon name="trash" />Delete</Button
        >
      {/if}
    {/snippet}
  </SettingsHeader>
  {#if name === s.orchestrator}
    <SettingsSection title="As orchestrator" />
    <OrchestratorRows {projectId} {s} {put} />
    <SettingsSection title="As an agent" />
  {/if}
  <SettingRow label="Engine" description="The coding agent it runs on.">
    <Select label="Engine" hideLabel options={engines} value={engine} lead={logo} onchange={pickEngine} />
  </SettingRow>
  <SettingRow label="Model">
    <Select label="Model" hideLabel options={models} value={own.model ?? agent.model} onchange={(v) => change({ model: v })} />
  </SettingRow>
  <SettingRow label="Machine" description="Where its sessions run.">
    <Select label="Machine" hideLabel options={machines} value={own.machine ?? agent.machine ?? machines[0]?.value ?? ''} onchange={(v) => change({ machine: v })} />
  </SettingRow>
  <SettingRow label="Steps before it checks in" description="On one work item, before it asks you how it is going.">
    <Slider label="Steps before it checks in" value={own.maxSteps ?? 40} min={5} max={200} step={5} format={(v) => `${v} steps`} onchange={(v) => change({ maxSteps: v })} />
  </SettingRow>
  <SettingRow label="Approves its own plans" description="Starts on a plan without waiting for you." compact>
    <Toggle label="Approves its own plans" checked={own.autoApprove ?? false} onchange={(v) => change({ autoApprove: v })} />
  </SettingRow>
  <SettingRow label="Reviews others' work" description="Another agent's branch waits for its review before it merges." compact>
    <Toggle label="Reviews others' work" checked={own.reviews ?? false} onchange={(v) => change({ reviews: v })} />
  </SettingRow>
  <SettingRow label="Paused" description="Finishes its step, then takes no new work." compact>
    <Toggle label="Paused" checked={own.paused ?? false} onchange={(v) => change({ paused: v })} />
  </SettingRow>
  <SettingRow label="Memory" description="{count('memory')} lessons it learned, here and in every project." compact>
    <Button href="{base}/memory">Open<Icon name="chevron-right" /></Button>
  </SettingRow>
  <SettingRow label="Instructions" description="{count('instruction')} standing instructions it follows." compact>
    <Button href="{base}/instructions">Open<Icon name="chevron-right" /></Button>
  </SettingRow>
{:else}
  <p class="dim">No agent named {name} in this project.</p>
{/if}

<style>
  .dim {
    color: var(--grey);
  }

  .logo {
    display: block;
  }

</style>
