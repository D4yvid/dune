<script lang="ts">
import DocView from '#lib/project/DocView.svelte';

let { data }: { data: { project: string; doc: string } } = $props();
</script>

{#key data.doc}
  <DocView projectId={data.project} docId={data.doc} />
{/key}
