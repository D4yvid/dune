<script lang="ts">
import ProjectSettingsView from '#lib/project/ProjectSettingsView.svelte';

let { data }: { data: { project: string } } = $props();
</script>

<ProjectSettingsView projectId={data.project} />
