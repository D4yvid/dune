<script lang="ts">
import type { Snippet } from 'svelte';
import type { TextSize } from './text-size.ts';

let {
  size = 'default',
  href,
  children,
  trailing,
}: {
  size?: TextSize;
  /** Makes the label a link to a page for the whole section. */
  href?: string;
  children: Snippet;
  trailing?: Snippet;
} = $props();
</script>

<div class="sec" data-text={size}>
  {#if href}
    <a class="label link" {href}>{@render children()}</a>
  {:else}
    <span class="label">{@render children()}</span>
  {/if}
  {#if trailing}
    <span class="trailing">{@render trailing()}</span>
  {/if}
</div>

<style>
  .sec {
    font-size: var(--size);
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-4) var(--space-6) var(--space-2);
    letter-spacing: 0.05em;
    font-weight: 700;
    color: var(--fg);
  }

  .label {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .link {
    color: inherit;
    text-decoration: none;
  }

  .link:hover {
    color: var(--fg-bright);
    text-decoration: underline;
  }

  .trailing {
    margin-left: auto;
  }
</style>
