<script lang="ts">
import { git } from '../../adapters/index.ts';
import {
  type DeployEnv,
  PERMISSIONS,
  type ProjectSettings,
} from '../../adapters/project-settings.ts';
import Icon from '../../components/Icon.svelte';
import Select from '../../components/Select.svelte';
import SettingRow from '../../components/SettingRow.svelte';
import Toggle from '../../components/Toggle.svelte';

/** Approvals › What needs me: deploys by environment, merges by branch, new permissions by kind. */
let {
  projectId,
  s,
  put,
}: {
  projectId: string;
  s: ProjectSettings;
  put: <K extends keyof ProjectSettings>(key: K, value: ProjectSettings[K]) => void;
} = $props();

const ENVS: { id: DeployEnv; label: string; description: string }[] = [
  { id: 'development', label: 'Development', description: 'Preview and dev environments.' },
  { id: 'staging', label: 'Staging', description: 'The last stop before production.' },
  { id: 'production', label: 'Production', description: 'What people use.' },
];

const others = $derived(
  git
    .branches(projectId)
    .filter((b) => !s.mergeBranches.includes(b))
    .map((b) => ({ value: b, label: b })),
);
const permit = (id: string, on: boolean) =>
  put('permissions', on ? [...s.permissions, id] : s.permissions.filter((p) => p !== id));
</script>

<h2 class="group">Deploys need me</h2>
{#each ENVS as env (env.id)}
  <SettingRow label="For {env.label.toLowerCase()}" description={env.description} compact>
    <Toggle
      label="Deploys to {env.label.toLowerCase()} need me"
      checked={s.approveDeploys[env.id]}
      onchange={(v) => put('approveDeploys', { ...s.approveDeploys, [env.id]: v })}
    />
  </SettingRow>
{/each}

<h2 class="group">Merges need me</h2>
<SettingRow label="For these branches" description="A merge into one of them waits in your inbox." stacked>
  <ul class="branches">
    {#each s.mergeBranches as branch (branch)}
      <li class="branch">
        <Icon name="git-branch" /><span class="name">{branch}</span>
        <button
          type="button"
          class="remove"
          aria-label="Stop asking for merges into {branch}"
          onclick={() => put('mergeBranches', s.mergeBranches.filter((b) => b !== branch))}><Icon name="close" /></button
        >
      </li>
    {:else}
      <li class="none">No branch: merges never wait for you.</li>
    {/each}
  </ul>
  {#if others.length}
    <Select
      label="Add a branch"
      hideLabel
      placeholder="Add a branch…"
      icon="plus"
      options={others}
      value=""
      onchange={(v) => put('mergeBranches', [...s.mergeBranches, v])}
    />
  {/if}
</SettingRow>

<h2 class="group">New permissions need me</h2>
{#each PERMISSIONS as p (p.id)}
  <SettingRow label={p.label} description={p.description} compact>
    <Toggle label="{p.label} needs me" checked={s.permissions.includes(p.id)} onchange={(v) => permit(p.id, v)} />
  </SettingRow>
{/each}

<style>
  .group {
    margin: var(--space-7) 0 var(--space-2);
    color: var(--grey);
    font-size: var(--text-small);
    font-weight: 400;
  }

  .group:first-child {
    margin-top: 0;
  }

  .branches {
    display: grid;
    gap: var(--space-2);
    margin: var(--space-2) 0 var(--space-3);
    padding: 0;
    list-style: none;
  }

  .branch {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    padding-left: var(--space-3);
    background: var(--bg0);
    color: var(--fg-bright);
  }

  .name {
    flex: 1;
  }

  .remove {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border: 0;
    background: none;
    color: var(--grey);
    cursor: pointer;
  }

  .remove:hover {
    color: var(--red);
  }

  .none {
    color: var(--grey-dim);
  }
</style>
