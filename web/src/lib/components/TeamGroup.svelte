<script lang="ts" module>
/** The semantic colours a team square can take. */
export type TeamTone = 'purple' | 'blue' | 'green' | 'aqua' | 'yellow' | 'orange' | 'red';
</script>

<script lang="ts">
import type { Snippet } from 'svelte';
import type { IconName } from '../icons/paths.ts';
import Icon from './Icon.svelte';

let {
  name,
  icon,
  tone = 'aqua',
  count,
  open = $bindable(true),
  children,
}: {
  name: string;
  icon: IconName;
  tone?: TeamTone;
  count: number;
  open?: boolean;
  children: Snippet;
} = $props();

const id = $props.id();
</script>

<section class="group">
  <button type="button" class="head" aria-expanded={open} aria-controls="{id}-members" onclick={() => (open = !open)}>
    <span class="badge" data-tone={tone}><Icon name={icon} size={12} snap={false} /></span>
    <span class="name">{name}</span>
    <span class="count">{count}</span>
    <span class="chevron" data-open={open}><Icon name="chevron-down" /></span>
  </button>
  {#if open}
    <div class="members" id="{id}-members">{@render children()}</div>
  {/if}
</section>

<style>
  .head {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    width: 100%;
    padding: var(--space-3) var(--space-6);
    border: 0;
    background: transparent;
    color: var(--grey);
    font: inherit;
    font-size: var(--text-small);
    text-align: left;
    cursor: pointer;
  }

  .head:hover {
    color: var(--fg-bright);
  }

  /* The team icon sits in an 18px square of its tone, the size of a sidebar icon. */
  .badge {
    display: grid;
    flex: none;
    place-items: center;
    width: 18px;
    height: 18px;
    background: color-mix(in srgb, var(--tone) 22%, transparent);
    color: var(--tone);
  }

  .badge[data-tone='purple'] {
    --tone: var(--purple);
  }

  .badge[data-tone='blue'] {
    --tone: var(--blue);
  }

  .badge[data-tone='green'] {
    --tone: var(--green);
  }

  .badge[data-tone='aqua'] {
    --tone: var(--aqua);
  }

  .badge[data-tone='yellow'] {
    --tone: var(--yellow);
  }

  .badge[data-tone='orange'] {
    --tone: var(--orange);
  }

  .badge[data-tone='red'] {
    --tone: var(--red);
  }

  .name {
    color: var(--fg);
    font-weight: bold;
  }

  .count {
    margin-left: auto;
  }

  .members {
    padding-top: var(--space-2);
  }

  /* A quarter turn, snapped: no tween through in-between angles. */
  .chevron {
    display: flex;
    transform: rotate(-90deg);
  }

  .chevron[data-open='true'] {
    transform: none;
  }
</style>
