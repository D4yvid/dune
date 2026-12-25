<script lang="ts">
import { Select } from 'bits-ui';
import Icon from './Icon.svelte';

type Option = { value: string; label: string };

let {
  label,
  options,
  value = $bindable(''),
  hideLabel = false,
  onchange,
}: {
  label: string;
  options: Option[];
  value?: string;
  /** Keep the label for screen readers only. */
  hideLabel?: boolean;
  onchange?: (value: string) => void;
} = $props();

const id = $props.id();
const current = $derived(options.find((o) => o.value === value));
</script>

<div class="select">
  <span class={['label', { 'visually-hidden': hideLabel }]} id="{id}-label">{label}</span>
  <Select.Root type="single" bind:value items={options} onValueChange={(next) => onchange?.(next)}>
    <Select.Trigger class="dune-select-trigger" aria-labelledby="{id}-label">
      <span class="value">{current?.label ?? 'Choose…'}</span>
      <Icon name="chevron-down" />
    </Select.Trigger>
    <Select.Portal>
      <Select.Content class="dune-select-content" sideOffset={4}>
        {#each options as option (option.value)}
          <Select.Item class="dune-select-item" value={option.value} label={option.label}>
            {#snippet children({ selected })}
              <span>{option.label}</span>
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
    min-height: 32px;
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
    border-left: var(--accent-w) solid var(--purple);
    background: var(--bg-dim);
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
