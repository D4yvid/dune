<script lang="ts">
import PeoplePanel from '#lib/project/PeoplePanel.svelte';

let { data }: { data: { project: string } } = $props();
</script>

<div class="people"><PeoplePanel projectId={data.project} /></div>

<style>
  .people {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    background: var(--bg-dim);
  }
</style>
