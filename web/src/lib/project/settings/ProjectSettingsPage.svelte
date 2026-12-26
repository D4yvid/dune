<script lang="ts">
import SettingsBody from '../../components/SettingsBody.svelte';
import { onMount } from 'svelte';
import { projectSettings, workspace } from '../../adapters/index.ts';
import type { ProjectSettings } from '../../adapters/project-settings.ts';
import PaneHeader from '../../components/PaneHeader.svelte';
import NotFound from '../../shell/NotFound.svelte';
import AgentPages from './AgentPages.svelte';
import MachinePages from './MachinePages.svelte';
import ProjectPages from './ProjectPages.svelte';
import SettingsIndex from '../../components/SettingsIndex.svelte';
import { settingsAt } from '../../settings/find.ts';
import { projectSettingsTree } from './tree.ts';

/** One page of a project's settings: a header with its icon, then its rows. */
let { projectId, path }: { projectId: string; path: string } = $props();

let revision = $state(0);

onMount(() => projectSettings.subscribe(() => revision++));

const s = $derived.by(() => {
  void revision;

  return projectSettings.get(projectId);
});
const put = <K extends keyof ProjectSettings>(key: K, value: ProjectSettings[K]) =>
  projectSettings.set(projectId, key, value);
const project = $derived(workspace.project(projectId));
const found = $derived(
  settingsAt(projectSettingsTree(projectId, s.orchestrator), `/p/${projectId}/settings/${path}`),
);
const [section = '', rest = ''] = $derived(path.split('/'));
</script>

{#if project && found}
  <PaneHeader icon={found.page?.icon ?? found.category.icon}
    title={found.page?.title ?? found.category.title}
    meta={found.page ? `${found.category.title} · ${project.name}` : `${project.name} settings`} />
  <SettingsBody>
      {#if !found.page}
        <SettingsIndex category={found.category} />
      {:else if section === 'agents'}
        <AgentPages {projectId} name={rest === 'defaults' ? undefined : decodeURIComponent(rest)} {s} {put} />
      {:else if section === 'machines'}
        <MachinePages id={rest} {s} {put} />
      {:else}
        <ProjectPages {projectId} page={rest ? `${section}/${rest}` : section} {s} {put} />
      {/if}
  </SettingsBody>
{:else}
  <NotFound title="No such settings page" href="/p/{projectId}/settings" label="Project settings" />
{/if}

