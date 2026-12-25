<script lang="ts">
import { setup, workspace } from '../../adapters/index.ts';
import type { AgentOverride, ProjectSettings } from '../../adapters/project-settings.ts';
import Avatar from '../../components/Avatar.svelte';
import Button from '../../components/Button.svelte';
import EntitySelect from '../../components/EntitySelect.svelte';
import Select from '../../components/Select.svelte';
import SettingRow from '../../components/SettingRow.svelte';
import Slider from '../../components/Slider.svelte';
import Toggle from '../../components/Toggle.svelte';
import { agentById, pickerAgents } from '../../home/agents.ts';
import { engineId, modelsOf } from '../../settings/engines.ts';
import { teamTone } from '../team-tone.ts';

/** Agents: the project's defaults, or one agent (`name`) and what the owner changed about it. */
let {
  projectId,
  name,
  s,
  put,
}: {
  projectId: string;
  name?: string;
  s: ProjectSettings;
  put: <K extends keyof ProjectSettings>(key: K, value: ProjectSettings[K]) => void;
} = $props();

const engines = pickerAgents(setup.state().installed).map((e) => ({ value: e.id, label: e.name }));
const machines = workspace.machines().map((m) => ({ value: m.id, label: m.name }));
const agent = $derived(name ? workspace.agents(projectId).find((a) => a.name === name) : undefined);
const own = $derived<AgentOverride>(name ? (s.agents[name] ?? {}) : {});
const leads = $derived.by(() => {
  const teams = workspace.teams(projectId);

  return workspace.agents(projectId).map((a) => {
    const team = teams.find((t) => t.id === a.team_id);

    return {
      value: a.name,
      title: a.name,
      subtitle: team ? `${team.name} · ${a.role}` : a.role,
      picture: a.picture,
      hue: team ? teamTone(team.icon) : undefined,
    };
  });
});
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
/** A new engine starts on its best model. */
const pickEngine = (next: string) =>
  change({ engine: next, model: modelsOf(next)[0] ?? own.model });
const change = (edit: AgentOverride) => {
  if (name) put('agents', { ...s.agents, [name]: { ...own, ...edit } });
};
</script>

{#snippet logo(id: string)}
  <img class="logo" src={agentById(id)?.logo} alt="" width="18" height="18" />
{/snippet}

{#if agent}
  <div class="who">
    <Avatar name={agent.name} src={agent.picture} size={48} status={agent.status} />
    <div>
      <p class="name">{agent.name}</p>
      <p class="dim">{agent.role}</p>
    </div>
  </div>
  <SettingRow label="Engine" description="The coding agent it runs on.">
    <Select label="Engine" hideLabel options={engines} value={engine} lead={logo} onchange={pickEngine} />
  </SettingRow>
  <SettingRow label="Model">
    <Select label="Model" hideLabel options={models} value={own.model ?? agent.model} onchange={(v) => change({ model: v })} />
  </SettingRow>
  <SettingRow label="Machine" description="Where its sessions run.">
    <Select
      label="Machine"
      hideLabel
      options={machines}
      value={own.machine ?? agent.machine ?? machines[0]?.value ?? ''}
      onchange={(v) => change({ machine: v })}
    />
  </SettingRow>
  <SettingRow label="Approves its own plans" description="Starts on a plan without waiting for you." compact>
    <Toggle label="Approves its own plans" checked={own.autoApprove ?? false} onchange={(v) => change({ autoApprove: v })} />
  </SettingRow>
  <SettingRow label="Paused" description="Finishes its step, then takes no new work." compact>
    <Toggle label="Paused" checked={own.paused ?? false} onchange={(v) => change({ paused: v })} />
  </SettingRow>
  <SettingRow label="Memory" description="{agent.memory_lessons} lessons learned in this project." compact>
    <Button variant="danger">Forget all</Button>
  </SettingRow>
{:else if !name}
  <SettingRow label="Orchestrator" description="Takes your prompts in the project's Chat.">
    <div class="wide">
      <EntitySelect label="Orchestrator" options={leads} value={s.orchestrator} onchange={(v) => put('orchestrator', v)} />
    </div>
  </SettingRow>
  <SettingRow label="New agents start on" description="The engine a new agent runs on.">
    <Select label="New agents start on" hideLabel options={engines} value={s.defaultEngine} lead={logo} onchange={(v) => put('defaultEngine', v)} />
  </SettingRow>
  <SettingRow label="Agents working at once" description="The rest wait their turn.">
    <Slider
      label="Agents working at once"
      value={Number(s.maxWorking)}
      min={1}
      max={16}
      format={(v) => `up to ${v}`}
      onchange={(v) => put('maxWorking', String(v))}
    />
  </SettingRow>
{:else}
  <p class="dim">No agent named {name} in this project.</p>
{/if}

<style>
  .who {
    display: flex;
    align-items: center;
    gap: var(--space-5);
    padding-bottom: var(--space-5);
    border-bottom: 1px solid var(--bg2);
  }

  .name {
    color: var(--fg-bright);
  }

  .dim {
    color: var(--grey);
  }

  .logo {
    display: block;
  }

  .wide {
    width: 260px;
  }
</style>
