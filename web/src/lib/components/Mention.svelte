<script lang="ts">
import Avatar from './Avatar.svelte';
import { TEXT_PX } from './pixel-grid.svelte.ts';
import type { TextSize } from './text-size.ts';

let {
  agent,
  size = 'default',
  src = null,
  onclick,
}: {
  agent: string;
  size?: TextSize;
  src?: string | null;
  onclick?: () => void;
} = $props();
</script>

{#if onclick}
  <button type="button" class="mention no-hit" title={agent} data-text={size} {onclick}>
    <Avatar name={agent} {src} size={TEXT_PX[size]} />
    <span class="name">{agent}</span>
  </button>
{:else}
  <span class="mention" title={agent} data-text={size}>
    <Avatar name={agent} {src} size={TEXT_PX[size]} />
    <span class="name">{agent}</span>
  </span>
{/if}

<style>
  .mention {
    font-size: var(--size);
    display: inline-flex;
    align-items: baseline;
    gap: var(--space-2);
    max-width: 100%;
    padding: 0 5px 0 var(--space-1);
    border: 1px solid var(--border-mention);
    background: var(--bg-purple);
    color: var(--fg-bright);
    font-family: inherit;
    line-height: inherit;
    vertical-align: baseline;
  }

  button.mention {
    cursor: pointer;
  }

  button.mention:hover {
    background: var(--purple);
    color: var(--bg-dim);
  }

  .mention :global(.avatar) {
    align-self: center;
  }

  .name {
    max-width: 16ch;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
