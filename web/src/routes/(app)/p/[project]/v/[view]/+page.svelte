<script lang="ts">
import ViewPane from '#lib/project/ViewPane.svelte';

let { data }: { data: { project: string; view: string } } = $props();
</script>

{#key data.view}
  <ViewPane projectId={data.project} viewId={data.view} />
{/key}
