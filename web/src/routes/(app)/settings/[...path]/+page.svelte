<script lang="ts">
import AppSettingsPage from '#lib/settings/AppSettingsPage.svelte';

let { data }: { data: { path: string } } = $props();
</script>

{#key data.path}
  <AppSettingsPage path={data.path} />
{/key}
