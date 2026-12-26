<script lang="ts">
import { git, setup, workspace } from '../../adapters/index.ts';
import type { ProjectSettings } from '../../adapters/project-settings.ts';
import EntitySelect from '../../components/EntitySelect.svelte';
import Select from '../../components/Select.svelte';
import SettingRow from '../../components/SettingRow.svelte';
import Slider from '../../components/Slider.svelte';
import { agentById, pickerAgents } from '../../home/agents.ts';
import { teamTone } from '../team-tone.ts';

/** What only the orchestrator's page holds: who it is, how it staffs work, and its branch. */
let {
  projectId,
  s,
  put,
}: {
  projectId: string;
  s: ProjectSettings;
  put: <K extends keyof ProjectSettings>(key: K, value: ProjectSettings[K]) => void;
} = $props();

const engines = pickerAgents(setup.state().installed).map((e) => ({ value: e.id, label: e.name }));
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
const branches = $derived([
  { value: '', label: `Default branch (${s.defaultBranch})` },
  ...git
    .branches(projectId)
    .filter((b) => b !== s.defaultBranch)
    .map((b) => ({ value: b, label: b })),
]);
</script>

{#snippet logo(id: string)}
  <img class="logo" src={agentById(id)?.logo} alt="" width="18" height="18" />
{/snippet}

<SettingRow label="Orchestrator" description="Takes your prompts in the project's Chat.">
  <EntitySelect label="Orchestrator" hideLabel options={leads} value={s.orchestrator} onchange={(v) => put('orchestrator', v)} />
</SettingRow>
<SettingRow label="Its branch" description="Where the orchestrator's own commits go.">
  <Select label="Orchestrator's branch" hideLabel icon="git-branch" options={branches} value={s.orchestratorBranch} onchange={(v) => put('orchestratorBranch', v)} />
</SettingRow>
<SettingRow label="New agents start on" description="The engine an agent it hires runs on.">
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

<style>
  .logo {
    display: block;
  }
</style>
