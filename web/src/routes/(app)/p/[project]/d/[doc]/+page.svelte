<script lang="ts">
import { page } from '$app/state';
import DocView from '#lib/project/DocView.svelte';

let { data }: { data: { project: string; doc: string } } = $props();

const rev = $derived(page.url.searchParams.get('rev') ?? undefined);
</script>

{#key `${data.doc}@${rev ?? ''}`}
  <DocView projectId={data.project} docId={data.doc} {rev} />
{/key}
