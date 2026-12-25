<script lang="ts">
import ProjectOverview from '#lib/project/ProjectOverview.svelte';
import ProjectGate from '#lib/project/ProjectGate.svelte';

let { data }: { data: { project: string } } = $props();
</script>

<!-- The project's inbox is its overview: what waits on the owner, beside who is working. -->
<ProjectGate projectId={data.project}><ProjectOverview projectId={data.project} /></ProjectGate>
