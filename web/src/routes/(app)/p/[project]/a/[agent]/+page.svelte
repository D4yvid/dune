<script lang="ts">
import AgentSessionView from '#lib/project/AgentSessionView.svelte';

let { data }: { data: { project: string; agent: string } } = $props();
</script>

{#key data.agent}
  <AgentSessionView projectId={data.project} name={data.agent} />
{/key}
