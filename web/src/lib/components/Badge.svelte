<script lang="ts">
import type { Snippet } from 'svelte';

let {
  tone = 'default',
  children,
}: {
  tone?: 'default' | 'warn' | 'red';
  children: Snippet;
} = $props();
</script>

<span class="badge" data-tone={tone}>{@render children()}</span>

<style>
  .badge {
    display: inline-flex;
    align-items: center;
    padding: 0 var(--space-3);
    background: var(--bg0);
    color: var(--fg);
    font-size: var(--text-tiny);
    line-height: 1.6;
    white-space: nowrap;
  }

  .badge[data-tone='warn'] {
    color: var(--yellow);
  }

  .badge[data-tone='red'] {
    background: var(--red);
    color: var(--bg-dim);
  }
</style>
