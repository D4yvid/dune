<script lang="ts" module>
import type { IconName } from '../icons/paths.ts';

/** A rich choice: a start segment (picture or icon), a title and an optional subtitle. */
export type EntityOption = {
  value: string;
  title: string;
  subtitle?: string;
  /** A picture for the start segment; null shows the avatar's initials. */
  picture?: string | null;
  icon?: IconName;
  /** A team hue for the title (see hue.ts). */
  hue?: string;
  /** The start icon's color, as a palette token (`var(--yellow)`). */
  iconColor?: string;
};
</script>

<script lang="ts">
import { Select } from 'bits-ui';
import type { Snippet } from 'svelte';
import Avatar from './Avatar.svelte';
import Icon from './Icon.svelte';

let {
  label,
  options,
  value = $bindable(''),
  hideLabel = false,
  start,
  onchange,
}: {
  label: string;
  options: EntityOption[];
  value?: string;
  /** Keep the label for screen readers only. */
  hideLabel?: boolean;
  /** Draw the start segment yourself; by default a picture, then an icon. */
  start?: Snippet<[EntityOption]>;
  onchange?: (value: string) => void;
} = $props();

const id = $props.id();
const current = $derived(options.find((o) => o.value === value));
const items = $derived(options.map((o) => ({ value: o.value, label: o.title })));
</script>

{#snippet lead(option: EntityOption)}
  {#if start}
    {@render start(option)}
  {:else if option.picture !== undefined}
    <Avatar name={option.title} src={option.picture} size={22} />
  {:else if option.icon}
    <Icon name={option.icon} />
  {/if}
{/snippet}

{#snippet entity(option: EntityOption, compact = false)}
  <span class="entity">
    <span class="lead" style:color={option.iconColor}>{@render lead(option)}</span>
    <span class="text">
      <span class="title" data-hue={option.hue}>{option.title}</span>
      {#if option.subtitle && !compact}<span class="subtitle">{option.subtitle}</span>{/if}
    </span>
  </span>
{/snippet}

<div class="entity-select">
  <span class={['label', { 'visually-hidden': hideLabel }]} id="{id}-label">{label}</span>
  <Select.Root type="single" bind:value {items} onValueChange={(next) => onchange?.(next)}>
    <Select.Trigger class="dune-select-trigger" aria-labelledby="{id}-label">
      {#if current}{@render entity(current, true)}{:else}<span class="title">Choose…</span>{/if}
      <Icon name="chevron-down" />
    </Select.Trigger>
    <Select.Portal>
      <Select.Content class="dune-select-content" sideOffset={4}>
        {#each options as option (option.value)}
          <Select.Item class="dune-select-item entity-item" value={option.value} label={option.title}>
            {#snippet children({ selected })}
              {@render entity(option)}
              {#if selected}<Icon name="check" />{/if}
            {/snippet}
          </Select.Item>
        {/each}
      </Select.Content>
    </Select.Portal>
  </Select.Root>
</div>

<style>
  .entity-select {
    display: inline-grid;
    gap: var(--space-2);
  }

  .label {
    color: var(--grey);
  }

  .entity {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    min-width: 0;
    text-align: left;
  }

  .lead {
    display: flex;
    flex: none;
    color: var(--grey);
  }

  .lead:empty {
    display: none;
  }

  .text {
    display: grid;
    min-width: 0;
  }

  .title {
    overflow: hidden;
    color: var(--hue, inherit);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .subtitle {
    overflow: hidden;
    color: var(--grey-dim);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* Two-line rows need room: taller than a plain select item. */
  :global(.dune-select-item.entity-item) {
    min-height: 44px;
    padding-block: var(--space-2);
  }
</style>
