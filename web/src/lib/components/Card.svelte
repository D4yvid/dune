<script lang="ts">
import type { Snippet } from 'svelte';
import type { TextSize } from './text-size.ts';

let {
  accent = 'none',
  size = 'default',
  onclick,
  children,
}: {
  accent?: 'none' | 'warn' | 'red' | 'blue';
  size?: TextSize;
  onclick?: () => void;
  children: Snippet;
} = $props();
</script>

{#if onclick}
  <button type="button" class="card interactive" data-accent={accent} data-text={size} {onclick}>
    {@render children()}
  </button>
{:else}
  <div class="card" data-accent={accent} data-text={size}>{@render children()}</div>
{/if}

<style>
  .card {
    font-size: var(--size);
    display: block;
    width: 100%;
    padding: var(--space-4) var(--space-5);
    border: 0;
    border-left: var(--accent-w) solid var(--bg3);
    background: var(--bg0);
    color: var(--fg);
    font-family: inherit;
    text-align: left;
  }

  .card[data-accent='warn'] {
    border-left-color: var(--yellow);
  }

  .card[data-accent='red'] {
    border-left-color: var(--red);
  }

  .card[data-accent='blue'] {
    border-left-color: var(--blue);
  }

  .interactive {
    cursor: pointer;
  }

  .interactive:hover {
    background: var(--bg1);
  }
</style>
