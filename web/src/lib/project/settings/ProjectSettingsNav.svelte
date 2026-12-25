<script lang="ts">
import { onMount } from 'svelte';
import { projectSettings, workspace } from '../../adapters/index.ts';
import SettingsTree from '../../components/SettingsTree.svelte';
import { projectSettingsTree } from './tree.ts';

/** The project's sidebar while its settings are open: their categories and pages. */
let { projectId, activePath }: { projectId: string; activePath: string } = $props();

let revision = $state(0);

onMount(() => projectSettings.subscribe(() => revision++));

const tree = $derived.by(() => {
  void revision;

  return projectSettingsTree(projectId, projectSettings.get(projectId).orchestrator);
});
const name = $derived(workspace.project(projectId)?.name ?? projectId);
</script>

<SettingsTree title="{name} settings" backHref="/p/{projectId}" backLabel="Back to {name}" categories={tree} {activePath} />
