<script lang="ts">
import { onMount } from 'svelte';
import { projectSettings, setup, workspace } from '../adapters/index.ts';
import type { ProjectSettings } from '../adapters/project-settings.ts';
import Checkbox from '../components/Checkbox.svelte';
import EntitySelect from '../components/EntitySelect.svelte';
import PaneHeader from '../components/PaneHeader.svelte';
import RadioGroup from '../components/RadioGroup.svelte';
import Select from '../components/Select.svelte';
import TextInput from '../components/TextInput.svelte';
import { pickerAgents } from '../home/agents.ts';
import NotFound from '../shell/NotFound.svelte';
import { teamTone } from './team-tone.ts';

let { projectId }: { projectId: string } = $props();

let revision = $state(0);

onMount(() => projectSettings.subscribe(() => revision++));

const project = $derived(workspace.project(projectId));
const s = $derived.by(() => {
  void revision;

  return projectSettings.get(projectId);
});
const put = <K extends keyof ProjectSettings>(key: K, value: ProjectSettings[K]) =>
  projectSettings.set(projectId, key, value);
const text =
  (key: 'description' | 'repoPath' | 'defaultBranch' | 'branchPrefix' | 'nixPackages') =>
  (e: Event) =>
    put(key, (e.currentTarget as HTMLInputElement).value);

const engines = pickerAgents(setup.state().installed);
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
const machines = workspace.machines();
const toggleMachine = (id: string, allowed: boolean) =>
  put(
    'blockedMachines',
    allowed ? s.blockedMachines.filter((m) => m !== id) : [...s.blockedMachines, id],
  );
</script>

{#if project}
  <PaneHeader icon="settings-cog" title="{project.name} settings" />
  <div class="body">
    <section class="group" aria-labelledby="general">
      <h2 id="general">General</h2>
      <TextInput label="Description" value={s.description} placeholder="What this project is for" onchange={text('description')} />
      <TextInput label="Repository" value={s.repoPath} onchange={text('repoPath')} />
      <TextInput label="Default branch" value={s.defaultBranch} onchange={text('defaultBranch')} />
    </section>

    <section class="group" aria-labelledby="agents">
      <h2 id="agents">Agents</h2>
      <EntitySelect label="Orchestrator" options={leads} value={s.orchestrator} onchange={(v) => put('orchestrator', v)} />
      <RadioGroup
        legend="New agents start on"
        choices={engines.map((e) => ({ value: e.id, label: e.name, image: e.logo }))}
        value={s.defaultEngine}
        onchange={(v) => put('defaultEngine', v)}
      />
      <Select
        label="Agents working at once"
        options={['2', '4', '6', '10', '16'].map((n) => ({ value: n, label: `up to ${n}` }))}
        value={s.maxWorking}
        onchange={(v) => put('maxWorking', v)}
      />
    </section>

    <section class="group" aria-labelledby="approvals">
      <h2 id="approvals">Approvals</h2>
      <p class="hint">What waits in your inbox before an agent goes ahead.</p>
      <Checkbox label="Plans approve themselves" showLabel checked={s.autoApprovePlans} onchange={(v) => put('autoApprovePlans', v)} />
      <Checkbox label="Deploys need me" showLabel checked={s.approveDeploys} onchange={(v) => put('approveDeploys', v)} />
      <Checkbox label="Merges need me" showLabel checked={s.approveMerges} onchange={(v) => put('approveMerges', v)} />
      <Checkbox label="New permissions need me" showLabel checked={s.approvePermissions} onchange={(v) => put('approvePermissions', v)} />
      <Select
        label="Notify me about"
        options={[
          { value: 'everything', label: 'everything' },
          { value: 'approvals', label: 'approvals only' },
          { value: 'nothing', label: 'nothing' },
        ]}
        value={s.notify}
        onchange={(v) => put('notify', v as ProjectSettings['notify'])}
      />
    </section>

    <section class="group" aria-labelledby="git">
      <h2 id="git">Git</h2>
      <Checkbox label="Sign commits with an Agent-used trailer" showLabel checked={s.agentTrailer} onchange={(v) => put('agentTrailer', v)} />
      <TextInput label="Agent branch prefix" value={s.branchPrefix} onchange={text('branchPrefix')} />
    </section>

    <section class="group" aria-labelledby="env">
      <h2 id="env">Environment</h2>
      <TextInput label="Nix packages" value={s.nixPackages} placeholder="git ripgrep jq" onchange={text('nixPackages')} />
      <p class="hint">In the project's shell: the Terminal and every agent's.</p>
      <fieldset class="machines">
        <legend>Machines agents may use</legend>
        {#each machines as machine (machine.id)}
          <Checkbox
            label={machine.name}
            showLabel
            checked={!s.blockedMachines.includes(machine.id)}
            onchange={(v) => toggleMachine(machine.id, v)}
          />
        {/each}
      </fieldset>
    </section>
  </div>
{:else}
  <NotFound title="Project not found" href="/" label="Back to Home" />
{/if}

<style>
  .body {
    display: grid;
    flex: 1;
    align-content: start;
    gap: var(--space-7);
    min-height: 0;
    padding: var(--space-6) var(--space-7);
    overflow-y: auto;
  }

  .group,
  .machines {
    display: grid;
    gap: var(--space-4);
    max-width: 560px;
    margin: 0;
    padding: 0;
    border: 0;
  }

  h2,
  legend {
    padding: 0;
    color: var(--fg-bright);
  }

  h2 {
    padding-bottom: var(--space-2);
    border-bottom: 1px solid var(--bg3);
  }

  .hint {
    color: var(--grey-dim);
  }
</style>
