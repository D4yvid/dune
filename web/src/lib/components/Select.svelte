<script lang="ts">
import { Select } from 'bits-ui';
import type { Snippet } from 'svelte';
import type { IconName } from '../icons/paths.ts';
import Icon from './Icon.svelte';

type Option = { value: string; label: string; icon?: IconName };

let {
  label,
  options,
  value = $bindable(''),
  hideLabel = false,
  borderless = false,
  chip = false,
  chevron = true,
  placeholder = 'Choose…',
  icon,
  lead,
  onchange,
}: {
  label: string;
  options: Option[];
  value?: string;
  /** Keep the label for screen readers only. */
  hideLabel?: boolean;
  /** No box: the icon, the text and the chevron are the control (a property row, a toolbar). */
  borderless?: boolean;
  /** Look like a chip (an "Add label" among the labels). */
  chip?: boolean;
  /** Show the chevron on the trigger. */
  chevron?: boolean;
  /** The trigger's text while nothing is chosen. */
  placeholder?: string;
  /** The trigger's icon while nothing is chosen (a + for "Add label"). */
  icon?: IconName;
  /** Draws what leads an option (a glyph, an avatar), in the trigger and the list; replaces `icon`. */
  lead?: Snippet<[value: string]>;
  onchange?: (value: string) => void;
} = $props();

const id = $props.id();
const current = $derived(options.find((o) => o.value === value));
</script>

{#snippet leading(option: Option | undefined)}
  {#if (option && (lead || option.icon)) || (!option && icon)}
    <span class="lead"
      >{#if option && lead}{@render lead(option.value)}{:else if option?.icon}<Icon name={option.icon} />{:else if icon}<Icon
          name={icon}
        />{/if}</span
    >
  {/if}
{/snippet}

<div class={['select', { borderless, 'as-chip': chip }]}>
  <span class={['label', { 'visually-hidden': hideLabel }]} id="{id}-label">{label}</span>
  <Select.Root type="single" bind:value items={options} onValueChange={(next) => onchange?.(next)}>
    <Select.Trigger class="dune-select-trigger" aria-labelledby="{id}-label">
      <span class="value">{@render leading(current)}<span class="ellipsis">{current?.label ?? placeholder}</span></span>
      {#if chevron}<Icon name="chevron-down" />{/if}
    </Select.Trigger>
    <Select.Portal>
      <Select.Content class="dune-select-content" sideOffset={4}>
        {#each options as option (option.value)}
          <Select.Item class="dune-select-item" value={option.value} label={option.label}>
            {#snippet children({ selected })}
              <span class="value">{@render leading(option)}<span>{option.label}</span></span>
              {#if selected}<Icon name="check" />{/if}
            {/snippet}
          </Select.Item>
        {/each}
      </Select.Content>
    </Select.Portal>
  </Select.Root>
</div>

<style>
  .select {
    display: inline-grid;
    gap: var(--space-2);
  }

  .borderless {
    display: grid;
  }

  /* The padding sits in a negative margin, so the text lines up with its neighbours and the hover fill shows. */
  .borderless :global(.dune-select-trigger) {
    min-width: 0;
    margin: 0 calc(var(--space-3) * -1);
    padding: 0 var(--space-3);
    border-color: transparent;
    background: none;
  }

  .borderless :global(.dune-select-trigger:hover),
  .borderless :global(.dune-select-trigger[data-state='open']) {
    border-color: transparent;
    background: var(--bg1);
    color: var(--fg-bright);
  }

  .as-chip {
    display: inline-grid;
  }

  .as-chip :global(.dune-select-trigger) {
    min-width: 0;
    height: auto;
    padding: 0 var(--space-3);
    border-style: dashed;
    color: var(--grey);
  }

  .as-chip :global(.dune-select-trigger:hover),
  .as-chip :global(.dune-select-trigger[data-state='open']) {
    background: var(--bg1);
  }

  .value {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    min-width: 0;
  }

  /* Every lead sits centred in the same 18px square, so the labels line up whatever the icon. */
  .lead {
    display: grid;
    flex: none;
    place-items: center;
    width: 18px;
    height: 18px;
  }

  .ellipsis {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .label {
    color: var(--grey);
  }

  /* Inputs stay at 16px or more, so phones do not zoom on focus. */
  :global(.dune-select-trigger) {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--icon-gap);
    min-width: 120px;
    height: var(--field-height);
    padding: 0 var(--space-3) 0 var(--space-4);
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
    color: var(--fg);
    font: inherit;
    font-size: var(--text);
    cursor: pointer;
  }

  :global(.dune-select-trigger:hover),
  :global(.dune-select-trigger[data-state='open']) {
    border-color: var(--purple);
    color: var(--fg-bright);
  }

  :global(.dune-select-content) {
    z-index: 50;
    min-width: var(--bits-select-anchor-width);
    padding: var(--space-2) 0;
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
  }

  :global(.dune-select-item .value) {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
  }

  :global(.dune-select-item) {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    min-height: 32px;
    padding: 0 var(--space-5);
    color: var(--fg);
    font-size: var(--text);
    cursor: pointer;
  }

  :global(.dune-select-item[data-highlighted]) {
    background: var(--bg-purple);
    color: var(--fg-bright);
  }

  :global(.dune-select-item[data-selected]) {
    color: var(--purple);
  }
</style>
