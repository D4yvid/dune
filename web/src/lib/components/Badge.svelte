<script lang="ts">
import type { Snippet } from 'svelte';
import type { TextSize } from './text-size.ts';

let {
  tone = 'default',
  size = 'default',
  children,
}: {
  tone?: 'default' | 'warn' | 'red';
  size?: TextSize;
  children: Snippet;
} = $props();
</script>

<span class="badge" data-tone={tone} data-text={size}>{@render children()}</span>

<style>
  .badge {
    font-size: var(--size);
    display: inline-flex;
    align-items: center;
    padding: 0 var(--space-3);
    background: var(--bg0);
    color: var(--fg);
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
