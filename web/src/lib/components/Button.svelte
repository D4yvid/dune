<script lang="ts">
import type { Snippet } from 'svelte';
import type { HTMLButtonAttributes } from 'svelte/elements';
import type { TextSize } from './text-size.ts';

type Props = HTMLButtonAttributes & {
  variant?: 'default' | 'primary' | 'danger';
  size?: TextSize;
  href?: string;
  children: Snippet;
};

let {
  variant = 'default',
  size = 'default',
  href,
  type = 'button',
  children,
  ...rest
}: Props = $props();
</script>

{#if href}
  <a class="btn" data-variant={variant} data-text={size} {href}>{@render children()}</a>
{:else}
  <button class="btn" data-variant={variant} data-text={size} {type} {...rest}>{@render children()}</button>
{/if}

<style>
  .btn {
    font-size: var(--size);
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    padding: 3px var(--space-5);
    border: 0;
    background: var(--bg0);
    color: var(--fg);
    font-family: inherit;
    text-decoration: none;
    cursor: pointer;
  }

  .btn:hover {
    background: var(--bg-purple);
    color: var(--fg-bright);
  }

  .btn[data-variant='primary'] {
    background: var(--bg-purple);
    color: var(--fg-bright);
  }

  .btn[data-variant='primary']:hover {
    background: var(--purple);
    color: var(--bg-dim);
  }

  /* A destructive action reads red before it is touched: a small red tint. */
  .btn[data-variant='danger'] {
    background: color-mix(in srgb, var(--red) 16%, var(--bg0));
    color: var(--red);
  }

  .btn[data-variant='danger']:hover {
    background: var(--red);
    color: var(--bg-dim);
  }

  .btn:active {
    transform: translateY(1px);
  }

  .btn:disabled {
    opacity: 0.5;
    cursor: default;
    pointer-events: none;
  }
</style>
