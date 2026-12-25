<script lang="ts">
import { workspace } from '#lib/adapters/index.ts';
import ProjectOverview from '#lib/project/ProjectOverview.svelte';
import NotFound from '#lib/shell/NotFound.svelte';

let { data }: { data: { project: string } } = $props();

const known = $derived(workspace.project(data.project) !== null);
</script>

<!-- Opening a project opens no view: wide screens show its overview, phones its sidebar. -->
{#if known}
  <ProjectOverview projectId={data.project} />
{:else}
  <NotFound title="Project not found" href="/" label="Back to Home" />
{/if}
