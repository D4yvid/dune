<script lang="ts">
import ChannelView from '#lib/project/ChannelView.svelte';

let { data }: { data: { project: string; thread: string } } = $props();
</script>

{#key data.thread}
  <ChannelView projectId={data.project} threadId={data.thread} />
{/key}
