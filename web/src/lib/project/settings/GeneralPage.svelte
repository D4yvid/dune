<script lang="ts">
import { onMount } from 'svelte';
import { git, hostFiles } from '../../adapters/index.ts';
import type { ProjectSettings } from '../../adapters/project-settings.ts';
import Button from '../../components/Button.svelte';
import FilePicker from '../../components/FilePicker.svelte';
import Icon from '../../components/Icon.svelte';
import Select from '../../components/Select.svelte';
import SettingRow from '../../components/SettingRow.svelte';
import TextInput from '../../components/TextInput.svelte';

/** Project › General: what it is for, where its code lives, and the branch work starts from. */
let {
  projectId,
  s,
  put,
}: {
  projectId: string;
  s: ProjectSettings;
  put: <K extends keyof ProjectSettings>(key: K, value: ProjectSettings[K]) => void;
} = $props();

let revision = $state(0);

onMount(() => git.subscribe(() => revision++));

const branches = $derived.by(() => {
  void revision;

  return git.branches(projectId).map((b) => ({ value: b, label: b }));
});
let browsing = $state(false);
let making = $state(false);
let name = $state('');
let error = $state<string | null>(null);

const create = () => {
  error = git.create(projectId, name.trim(), s.defaultBranch);

  if (error) return;

  put('defaultBranch', name.trim());
  making = false;
  name = '';
};
</script>

<SettingRow label="Description" description="What this project is for; agents read it first." stacked>
  <TextInput
    label="Description"
    hideLabel
    value={s.description}
    placeholder="What this project is for"
    onchange={(e) => put('description', e.currentTarget.value)}
  />
</SettingRow>
<SettingRow label="Repository" description="The folder on the devbox that holds the code." stacked>
  {#if browsing}
    <FilePicker
      label="Repository folder"
      list={hostFiles.list}
      start={s.repoPath || hostFiles.home()}
      onpick={(path) => {
        put('repoPath', path);
        browsing = false;
      }}
      oncancel={() => (browsing = false)}
    />
  {:else}
    <div class="line">
      <span class="path"><Icon name="folder" />{s.repoPath}</span>
      <Button onclick={() => (browsing = true)}>Change</Button>
    </div>
  {/if}
</SettingRow>
<SettingRow label="Default branch" description="Work items branch from here and merge back." stacked>
  <div class="line">
    <div class="grow">
      <Select label="Default branch" hideLabel icon="git-branch" options={branches} value={s.defaultBranch} onchange={(v) => put('defaultBranch', v)} />
    </div>
    {#if !making}<Button onclick={() => (making = true)}><Icon name="plus" />New branch</Button>{/if}
  </div>
  {#if making}
    <form
      class="line"
      onsubmit={(e) => {
        e.preventDefault();
        create();
      }}
    >
      <div class="grow">
        <TextInput label="New branch name" hideLabel placeholder="New branch, from {s.defaultBranch}" bind:value={name} invalid={!!error} />
      </div>
      <Button onclick={() => ((making = false), (error = null))}>Cancel</Button>
      <Button type="submit" variant="primary">Create</Button>
    </form>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  {/if}
</SettingRow>

<style>
  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
    margin-top: var(--space-2);
  }

  .grow {
    flex: 1;
    min-width: 200px;
  }

  .path {
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--icon-gap);
    min-width: 0;
    color: var(--fg-bright);
    overflow-wrap: anywhere;
  }

  .error {
    margin: var(--space-2) 0 0;
    color: var(--red);
    font-size: var(--text-small);
  }
</style>
