<script lang="ts">
import ConversationView from '#lib/home/ConversationView.svelte';

let { data }: { data: { id: string } } = $props();
</script>

<!-- Keyed: another conversation gets a fresh composer, feed and busy state. -->
{#key data.id}
  <ConversationView id={data.id} />
{/key}
