<script lang="ts">
import WorkItemView from '#lib/project/work/WorkItemView.svelte';

let { data }: { data: { project: string; item: string } } = $props();
</script>

{#key data.item}
  <WorkItemView projectId={data.project} itemId={data.item} />
{/key}
