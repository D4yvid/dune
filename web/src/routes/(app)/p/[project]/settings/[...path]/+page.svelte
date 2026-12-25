<script lang="ts">
import ProjectSettingsPage from '#lib/project/settings/ProjectSettingsPage.svelte';

let { data }: { data: { project: string; path: string } } = $props();
</script>

{#key data.path}
  <ProjectSettingsPage projectId={data.project} path={data.path} />
{/key}
