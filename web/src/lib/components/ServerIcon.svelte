<script lang="ts">
import type { IconName } from '../icons/paths.ts';
import Avatar from './Avatar.svelte';
import Icon from './Icon.svelte';

type Variant = 'project' | 'home' | 'agents' | 'add' | 'settings';

let {
  label,
  variant = 'project',
  active = false,
  pending = 0,
  working = false,
  src = null,
  href,
  onclick,
}: {
  label: string;
  variant?: Variant;
  active?: boolean;
  pending?: number;
  working?: boolean;
  src?: string | null;
  /** Renders a link instead of a button, for navigation. */
  href?: string;
  onclick?: () => void;
} = $props();

const ICONS: Record<Exclude<Variant, 'project'>, IconName> = {
  home: 'home',
  agents: 'robot',
  add: 'plus',
  settings: 'settings-cog',
};

const pip = $derived(pending > 99 ? '99+' : String(pending));
</script>

{#snippet face()}
  {#if variant === 'project'}
    <Avatar name={label} {src} size={44} fit />
  {:else}
    <Icon name={ICONS[variant]} size="large" />
  {/if}
  {#if pending > 0}<span class="pip">{pip}</span>{/if}
  {#if working}<span class="dot" aria-hidden="true"></span>{/if}
{/snippet}

{#if href}
  <a
    class={["srv", { "pixel-ring": active }]}
    data-variant={variant}
    aria-label={label}
    data-tooltip={label}
    data-tooltip-instant
    data-tooltip-side="right"
    aria-current={active ? 'true' : undefined}
    {href}
  >
    {@render face()}
  </a>
{:else}
  <button
    type="button"
    class={["srv", { "pixel-ring": active }]}
    data-variant={variant}
    aria-label={label}
    data-tooltip={label}
    data-tooltip-instant
    data-tooltip-side="right"
    aria-current={active ? 'true' : undefined}
    {onclick}
  >
    {@render face()}
  </button>
{/if}

<style>
  .srv {
    position: relative;
    display: flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: 44px;
    height: 44px;
    padding: 0;
    border: 0;
    background: var(--bg0);
    color: var(--fg);
    text-decoration: none;
    cursor: pointer;
  }

  .srv:hover {
    background: var(--bg-purple);
    color: var(--fg-bright);
  }

  .srv[aria-current='true'] {
    background: var(--bg-purple);
    color: var(--fg-bright);
  }

  .srv[aria-current='true']::before {
    content: '';
    position: absolute;
    left: -10px;
    top: 8px;
    width: 4px;
    height: 28px;
    background: var(--fg-bright);
  }

  .srv[data-variant='add'] {
    border: 1px dashed var(--bg3);
    background: var(--bg-dim);
    color: var(--green);
  }

  .pip {
    position: absolute;
    right: -4px;
    bottom: -4px;
    display: flex;
    align-items: center;
    justify-content: center;
    min-width: 16px;
    height: 16px;
    padding: 0 3px;
    border: 2px solid var(--bg-rail);
    background: var(--red);
    color: var(--bg-dim);
    font-size: var(--text-tiny);
    line-height: 1;
  }

  .dot {
    position: absolute;
    top: -3px;
    right: -3px;
    width: 10px;
    height: 10px;
    border: 2px solid var(--bg-rail);
    background: var(--yellow);
  }
</style>
