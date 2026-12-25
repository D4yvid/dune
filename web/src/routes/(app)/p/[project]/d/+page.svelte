<script lang="ts">
import DocsSearch from '#lib/project/DocsSearch.svelte';
import ProjectGate from '#lib/project/ProjectGate.svelte';

let { data }: { data: { project: string } } = $props();
</script>

<ProjectGate projectId={data.project}><DocsSearch projectId={data.project} /></ProjectGate>
