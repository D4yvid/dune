<script lang="ts">
let { names }: { names: string[] } = $props();
</script>

{#if names.length > 0}
  <p class="seen">✓ seen by {names.join(' · ')}</p>
{/if}

<style>
  .seen {
    padding-left: 44px;
    color: var(--grey-dim);
    font-size: var(--text-small);
  }
</style>
