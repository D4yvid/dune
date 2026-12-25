<script lang="ts">
import ComingSoon from '#lib/shell/ComingSoon.svelte';

let { data }: { data: { project: string } } = $props();
</script>

<ComingSoon title={data.project} line="The project screen comes next." />
