<script lang="ts">
import Icon from './Icon.svelte';

let { names }: { names: string[] } = $props();
</script>

{#if names.length > 0}
  <p class="seen"><Icon name="check" /> seen by {names.join(' · ')}</p>
{/if}

<style>
  .seen {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    padding-left: 44px;
    color: var(--grey-dim);
    font-size: var(--text-small);
  }
</style>
