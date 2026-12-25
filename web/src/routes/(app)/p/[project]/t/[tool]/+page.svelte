<script lang="ts">
import ToolView from '#lib/project/ToolView.svelte';

let { data }: { data: { project: string; tool: string } } = $props();
</script>

{#key data.tool}
  <ToolView projectId={data.project} toolId={data.tool} />
{/key}
