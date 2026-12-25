<script lang="ts">
import { goto } from '$app/navigation';
import { firstChannelPath } from '#lib/project/live.svelte.ts';
import PeoplePanel from '#lib/project/PeoplePanel.svelte';
import ProjectGate from '#lib/project/ProjectGate.svelte';
import { viewport } from '#lib/shell/viewport.svelte.ts';

let { data }: { data: { project: string } } = $props();

// Wide screens already show Team and Machines beside the channel: go there instead.
$effect(() => {
  const path = firstChannelPath(data.project);

  if (path && !viewport.narrow) void goto(path, { replaceState: true });
});
</script>

<ProjectGate projectId={data.project}>
  <div class="people"><PeoplePanel projectId={data.project} /></div>
</ProjectGate>

<style>
  .people {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    background: var(--bg-dim);
  }
</style>
