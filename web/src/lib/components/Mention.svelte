<script lang="ts">
import type { IconName } from '../icons/paths.ts';
import Avatar from './Avatar.svelte';
import Icon from './Icon.svelte';
import type { TextSize } from './text-size.ts';

let {
  agent,
  size = 'default',
  src = null,
  icon,
  href,
  onclick,
  token,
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
  /** What copying the chip puts in the text (`@Tony`, `@work:CLUB-28`). */
  token?: string;
} = $props();
</script>

{#snippet face()}
  <!-- Chip faces are always the 18px icon grid, whatever the text size. -->
  {#if icon}<Icon name={icon} />{:else}<Avatar name={agent} {src} size={18} />{/if}
{/snippet}

{#if href}
  <a class="mention link" {href} data-tooltip={agent} data-text={size} data-token={token}>
    {@render face()}
    <span class="name">{agent}</span>
  </a>
{:else if onclick}
  <button type="button" class="mention no-hit" data-tooltip={agent} data-text={size} data-token={token} {onclick}>
    {@render face()}
    <span class="name">{agent}</span>
  </button>
{:else}
  <span class="mention" data-tooltip={agent} data-text={size} data-token={token}>
    {@render face()}
    <span class="name">{agent}</span>
  </span>
{/if}

<style>
  /* One line tall exactly: an inset outline instead of a border, so the chip never grows its line. */
  .mention {
    font-size: var(--size);
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    height: 1lh;
    max-width: 100%;
    padding: 0 4px 0 2px;
    border: 0;
    box-shadow: inset 0 0 0 1px var(--border-mention);
    background: var(--bg-purple);
    color: var(--fg-bright);
    font-family: inherit;
    line-height: inherit;
    white-space: nowrap;
    vertical-align: top;
  }

  button.mention,
  .link {
    cursor: pointer;
    text-decoration: none;
  }

  button.mention:hover,
  .link:hover {
    background: color-mix(in srgb, var(--purple) 30%, var(--bg-purple));
  }

  .mention :global(.avatar),
  .mention :global(.icon) {
    flex: none;
  }

  .name {
    display: inline-block;
    max-width: 16ch;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
