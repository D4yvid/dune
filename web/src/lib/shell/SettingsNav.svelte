<script lang="ts">
import SettingsTree from '../components/SettingsTree.svelte';
import { appSettingsTree } from '../settings/tree.ts';

let { activePath }: { activePath: string } = $props();
</script>

<SettingsTree title="Settings" backHref="/" backLabel="Back to Home" categories={appSettingsTree()} {activePath} />
