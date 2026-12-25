<script lang="ts">
import { onMount } from 'svelte';
import { goto } from '$app/navigation';
import { workspace } from '#lib/adapters/index.ts';
import NotFound from '#lib/shell/NotFound.svelte';
import { viewport } from '#lib/shell/viewport.svelte.ts';

let { data }: { data: { project: string } } = $props();

const known = $derived(workspace.project(data.project) !== null);

// On phones the sidebar level is the project; wide screens open its first channel.
onMount(() => {
  const channel = workspace.threads(data.project).find((t) => t.parent === null);

  if (channel && !viewport.narrow)
    void goto(`/p/${data.project}/c/${channel.id}`, { replaceState: true });
});
</script>

{#if !known}
  <NotFound title="Project not found" href="/" label="Back to Home" />
{/if}
