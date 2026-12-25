<script lang="ts">
import type { IconName } from '../icons/paths.ts';
import Avatar from './Avatar.svelte';
import Icon from './Icon.svelte';
import { TEXT_PX } from './pixel-grid.svelte.ts';
import type { TextSize } from './text-size.ts';

let {
  agent,
  size = 'default',
  src = null,
  icon,
  href,
  onclick,
}: {
  /** The name shown: an agent, or a channel's title. */
  agent: string;
  size?: TextSize;
  src?: string | null;
  /** Drawn in place of the picture, e.g. 'hash' for a channel. */
  icon?: IconName;
  /** Makes the mention a link (a channel). */
  href?: string;
  onclick?: () => void;
} = $props();
</script>

{#snippet face()}
  {#if icon}<Icon name={icon} size={TEXT_PX[size]} snap={false} />{:else}<Avatar
      name={agent}
      {src}
      size={TEXT_PX[size]}
    />{/if}
{/snippet}

{#if href}
  <a class="mention link" {href} title={agent} data-text={size}>
    {@render face()}
    <span class="name">{agent}</span>
  </a>
{:else if onclick}
  <button type="button" class="mention no-hit" title={agent} data-text={size} {onclick}>
    {@render face()}
    <span class="name">{agent}</span>
  </button>
{:else}
  <span class="mention" title={agent} data-text={size}>
    {@render face()}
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

  button.mention,
  .link {
    cursor: pointer;
    text-decoration: none;
  }

  button.mention:hover,
  .link:hover {
    background: var(--purple);
    color: var(--bg-dim);
  }

  .mention :global(.avatar),
  .mention :global(.icon) {
    align-self: center;
  }

  .name {
    max-width: 16ch;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
