<script lang="ts">
import { goto } from '$app/navigation';
import PeoplePanel from '#lib/project/PeoplePanel.svelte';
import ProjectGate from '#lib/project/ProjectGate.svelte';
import { viewport } from '#lib/shell/viewport.svelte.ts';

let { data }: { data: { project: string } } = $props();

// Wide screens show Team and Machines beside a channel: the project's overview stands in.
$effect(() => {
  if (!viewport.narrow) void goto(`/p/${data.project}`, { replaceState: true });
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
