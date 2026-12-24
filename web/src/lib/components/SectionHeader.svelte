<script lang="ts">
import type { Snippet } from 'svelte';

let { children, trailing }: { children: Snippet; trailing?: Snippet } = $props();
</script>

<div class="sec">
  <span class="label">{@render children()}</span>
  {#if trailing}
    <span class="trailing">{@render trailing()}</span>
  {/if}
</div>

<style>
  .sec {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-4) var(--space-6) var(--space-2);
    font-size: var(--text-tiny);
    letter-spacing: 0.05em;
    color: var(--grey);
  }

  .label {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .trailing {
    margin-left: auto;
  }
</style>
