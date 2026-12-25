<script lang="ts">
import { goto } from '$app/navigation';
import { viewport } from '#lib/shell/viewport.svelte.ts';

let { data }: { data: { project: string } } = $props();

$effect(() => {
  if (!viewport.narrow) void goto(`/p/${data.project}/settings/general`, { replaceState: true });
});
</script>
