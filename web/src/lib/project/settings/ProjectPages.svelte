<script lang="ts">
import type { ProjectSettings } from '../../adapters/project-settings.ts';
import Select from '../../components/Select.svelte';
import SettingRow from '../../components/SettingRow.svelte';
import TextInput from '../../components/TextInput.svelte';
import Toggle from '../../components/Toggle.svelte';

/** The project's own pages: General, Git, Nix, what needs the owner, and notifications. */
let {
  page,
  s,
  put,
}: {
  page: string;
  s: ProjectSettings;
  put: <K extends keyof ProjectSettings>(key: K, value: ProjectSettings[K]) => void;
} = $props();

type TextKey = 'description' | 'repoPath' | 'defaultBranch' | 'branchPrefix' | 'nixPackages';
const text = (key: TextKey) => (e: Event) => put(key, (e.currentTarget as HTMLInputElement).value);
</script>

{#snippet field(key: TextKey, label: string, placeholder = '')}
  <div class="field"><TextInput {label} hideLabel value={s[key]} {placeholder} onchange={text(key)} /></div>
{/snippet}

{#if page === 'general'}
  <SettingRow label="Description" description="What this project is for; agents read it first." stacked>
    {@render field('description', 'Description', 'What this project is for')}
  </SettingRow>
  <SettingRow label="Repository" description="Where the code lives on the machines.">
    {@render field('repoPath', 'Repository')}
  </SettingRow>
  <SettingRow label="Default branch" description="Work items branch from here and merge back.">
    {@render field('defaultBranch', 'Default branch')}
  </SettingRow>
{:else if page === 'git'}
  <SettingRow label="Agent-used trailer" description="Every agent commit names the agent that made it." compact>
    <Toggle label="Agent-used trailer" checked={s.agentTrailer} onchange={(v) => put('agentTrailer', v)} />
  </SettingRow>
  <SettingRow label="Branch prefix" description="Agents open their branches under it.">
    {@render field('branchPrefix', 'Branch prefix')}
  </SettingRow>
{:else if page === 'nix'}
  <SettingRow label="Nix packages" description="In the project's shell: the Terminal and every agent's." stacked>
    {@render field('nixPackages', 'Nix packages', 'git ripgrep jq')}
  </SettingRow>
{:else if page === 'approvals/rules'}
  <SettingRow label="Plans approve themselves" description="Agents start on a plan without waiting for you." compact>
    <Toggle label="Plans approve themselves" checked={s.autoApprovePlans} onchange={(v) => put('autoApprovePlans', v)} />
  </SettingRow>
  <SettingRow label="Deploys need me" description="A deploy waits in your inbox." compact>
    <Toggle label="Deploys need me" checked={s.approveDeploys} onchange={(v) => put('approveDeploys', v)} />
  </SettingRow>
  <SettingRow label="Merges need me" description="A merge into the default branch waits in your inbox." compact>
    <Toggle label="Merges need me" checked={s.approveMerges} onchange={(v) => put('approveMerges', v)} />
  </SettingRow>
  <SettingRow label="New permissions need me" description="A tool or a machine an agent never used before." compact>
    <Toggle label="New permissions need me" checked={s.approvePermissions} onchange={(v) => put('approvePermissions', v)} />
  </SettingRow>
{:else if page === 'notifications'}
  <SettingRow label="Notify me about" description="What reaches your phone and this browser.">
    <Select
      label="Notify me about"
      hideLabel
      options={[
        { value: 'everything', label: 'Everything' },
        { value: 'approvals', label: 'Approvals only' },
        { value: 'nothing', label: 'Nothing' },
      ]}
      value={s.notify}
      onchange={(v) => put('notify', v as ProjectSettings['notify'])}
    />
  </SettingRow>
{/if}

<style>
  .field {
    width: 260px;
  }

  :global(.stacked) .field {
    width: 100%;
  }
</style>
