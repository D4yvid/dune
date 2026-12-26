<script lang="ts">
import ChannelView from '#lib/project/ChannelView.svelte';

let { data }: { data: { project: string; thread: string; message: string | null } } = $props();
</script>

{#key data.thread}
  <ChannelView projectId={data.project} threadId={data.thread} focus={data.message} />
{/key}
