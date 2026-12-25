<script lang="ts">
import { onMount } from 'svelte';
import { projectSettings, workspace } from '../../adapters/index.ts';
import type { ProjectSettings } from '../../adapters/project-settings.ts';
import PaneHeader from '../../components/PaneHeader.svelte';
import NotFound from '../../shell/NotFound.svelte';
import AgentPages from './AgentPages.svelte';
import MachinePages from './MachinePages.svelte';
import ProjectPages from './ProjectPages.svelte';
import { projectSettingsTree, settingsPageAt } from './tree.ts';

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
  settingsPageAt(
    projectSettingsTree(projectId, s.orchestrator),
    `/p/${projectId}/settings/${path}`,
  ),
);
const [section = '', rest = ''] = $derived(path.split('/'));
</script>

{#if project && found}
  <PaneHeader icon={found.page.icon ?? found.category.icon} title={found.page.title} meta="{found.category.title} · {project.name}" />
  <div class="body">
    <div class="rows">
      {#if section === 'agents'}
        <AgentPages {projectId} name={rest ? decodeURIComponent(rest) : undefined} {s} {put} />
      {:else if section === 'machines'}
        <MachinePages id={rest} {s} {put} />
      {:else}
        <ProjectPages page={section} {s} {put} />
      {/if}
    </div>
  </div>
{:else}
  <NotFound title="No such settings page" href="/p/{projectId}/settings" label="Project settings" />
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
</style>
