<script lang="ts">
import { onMount } from 'svelte';
import { goto } from '$app/navigation';
import { viewport } from '#lib/shell/viewport.svelte.ts';

// On phones the sidebar level is the section list; wide screens open the first section.
onMount(() => {
  if (!viewport.narrow) void goto('/settings/account', { replaceState: true });
});
</script>
