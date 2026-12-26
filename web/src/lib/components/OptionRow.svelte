<script lang="ts">
import Checkbox from './Checkbox.svelte';
import type { IconName } from '../icons/paths.ts';
import Icon from './Icon.svelte';

let {
  name,
  description,
  logo,
  icon,
  checked = $bindable(false),
  progress = null,
  onchange,
}: {
  name: string;
  description: string;
  /** The official logo; without one, a package glyph. */
  logo?: string;
  /** Without a logo: a pixel icon for what it is. */
  icon?: IconName;
  checked?: boolean;
  /** An install (or a removal) under way: 0 to 1, drawn as a fill behind the row. */
  progress?: { value: number; removing: boolean; done?: boolean } | null;
  onchange?: (checked: boolean) => void;
} = $props();

const id = $props.id();
</script>

<label class={['row', { checked, busy: !!progress }]}>
  {#if progress || checked}
    <span
      class={['fill', { removing: progress?.removing }]}
      style:transform="scaleX({progress ? progress.value : 1})"
      aria-hidden="true"
    ></span>
  {/if}
  {#if progress?.done}<span class={['flash', { removing: progress.removing }]} aria-hidden="true"></span>{/if}
  <Checkbox label={name} bind:checked describedby="{id}-desc" {onchange} />
  {#if logo}<img class="logo" src={logo} alt="" width="24" height="24" />{:else}<span class="logo glyph"><Icon name={icon ?? 'archive'} /></span>{/if}
  <span class="text">
    <span class="name">{name}</span>
    <span class="desc" id="{id}-desc">{description}</span>
  </span>
</label>

<style>
  .row {
    position: relative;
    isolation: isolate;
    display: flex;
    align-items: center;
    gap: var(--space-5);
    padding: var(--space-4) var(--space-5);
    border-left: var(--accent-w) solid transparent;
    cursor: pointer;
  }

  .row:hover {
    background: var(--bg1);
  }

  .checked {
    border-left-color: var(--purple);
  }

  /* The install's progress behind the row: purple while it comes in, staying full once in; red while it goes. */
  .fill {
    position: absolute;
    z-index: -1;
    inset: 0;
    background: color-mix(in srgb, var(--purple) 14%, transparent);
    transform-origin: left;
    transition: transform 160ms steps(4, end);
  }

  .removing {
    background: color-mix(in srgb, var(--red) 16%, transparent);
  }

  /* A finished job flashes for a second: green once it is in, red once it is gone. */
  .flash {
    position: absolute;
    z-index: -1;
    inset: 0;
    background: color-mix(in srgb, var(--green) 26%, transparent);
    animation: flash 1s steps(1, end) forwards;
  }

  .flash.removing {
    background: color-mix(in srgb, var(--red) 26%, transparent);
  }

  @keyframes flash {
    0%,
    50% {
      opacity: 1;
    }

    25%,
    75% {
      opacity: 0.3;
    }

    100% {
      opacity: 0;
    }
  }

  .logo {
    flex: none;
  }

  .glyph {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    color: var(--grey);
  }

  .text {
    display: grid;
    min-width: 0;
  }

  .name {
    color: var(--fg-bright);
  }

  .desc {
    overflow: hidden;
    color: var(--grey);
    font-size: var(--text-small);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
