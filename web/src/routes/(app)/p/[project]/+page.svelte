<script lang="ts">
import { goto } from '$app/navigation';
import { workspace } from '#lib/adapters/index.ts';
import { firstChannelPath } from '#lib/project/live.svelte.ts';
import NotFound from '#lib/shell/NotFound.svelte';
import { viewport } from '#lib/shell/viewport.svelte.ts';

let { data }: { data: { project: string } } = $props();

const known = $derived(workspace.project(data.project) !== null);

// On phones the sidebar level is the project; wide screens (also after a rotation) open its first channel.
$effect(() => {
  const path = firstChannelPath(data.project);

  if (path && !viewport.narrow) void goto(path, { replaceState: true });
});
</script>

{#if !known}
  <NotFound title="Project not found" href="/" label="Back to Home" />
{/if}
