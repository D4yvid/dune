<script lang="ts">
import SettingsBody from '../../components/SettingsBody.svelte';
import { onMount } from 'svelte';
import { projectSettings, workspace } from '../../adapters/index.ts';
import type { ProjectSettings } from '../../adapters/project-settings.ts';
import PaneHeader from '../../components/PaneHeader.svelte';
import NotFound from '../../shell/NotFound.svelte';
import AgentPages from './AgentPages.svelte';
import AgentsIndex from './AgentsIndex.svelte';
import MachinePages from './MachinePages.svelte';
import NotesPage from './NotesPage.svelte';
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
const SUBS: Record<string, string> = { memory: 'Memory', instructions: 'Instructions' };
</script>

{#if project && found}
  <PaneHeader icon={found.sub ? (found.sub === 'memory' ? 'notebook' : 'notes') : (found.page?.icon ?? found.category.icon)}
    title={found.sub ? SUBS[found.sub] ?? found.sub : (found.page?.title ?? found.category.title)}
    meta={found.sub ? `${found.page?.title} · ${project.name}` : found.page ? `${found.category.title} · ${project.name}` : `${project.name} settings`} />
  <SettingsBody fill={section === 'tools' && !!rest}>
      {#if !found.page && section === 'agents'}
        <AgentsIndex {projectId} orchestrator={s.orchestrator} />
      {:else if !found.page}
        <SettingsIndex category={found.category} />
      {:else if section === 'agents'}
        {#if found.sub === 'memory' || found.sub === 'instructions'}
          <NotesPage {projectId} agent={decodeURIComponent(rest)} kind={found.sub === 'memory' ? 'memory' : 'instruction'} />
        {:else}
          <AgentPages {projectId} name={decodeURIComponent(rest)} {s} {put} />
        {/if}
      {:else if section === 'machines'}
        <MachinePages {projectId} id={rest} {s} {put} />
      {:else}
        <ProjectPages {projectId} page={rest ? `${section}/${rest}` : section} {s} {put} />
      {/if}
  </SettingsBody>
{:else}
  <NotFound title="No such settings page" href="/p/{projectId}/settings" label="Project settings" />
{/if}

