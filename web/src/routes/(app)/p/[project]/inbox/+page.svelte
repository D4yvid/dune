<script lang="ts">
import InboxView from '#lib/project/InboxView.svelte';
import ProjectGate from '#lib/project/ProjectGate.svelte';

let { data }: { data: { project: string } } = $props();
</script>

<ProjectGate projectId={data.project}><InboxView projectId={data.project} /></ProjectGate>
