<script lang="ts">
import Icon from './Icon.svelte';

let {
  label,
  checked = $bindable(false),
  describedby,
  showLabel = false,
  onchange,
}: {
  label: string;
  /** Draw the label beside the box; off when the caller labels it (an option row). */
  showLabel?: boolean;
  checked?: boolean;
  describedby?: string;
  onchange?: (checked: boolean) => void;
} = $props();
</script>

{#snippet control()}
<input
  class="native"
  type="checkbox"
  aria-label={label}
  aria-describedby={describedby}
  bind:checked
  onchange={() => onchange?.(checked)}
/>
<span class="box" aria-hidden="true">{#if checked}<Icon name="check" size={12} />{/if}</span>
{/snippet}

{#if showLabel}
  <label class="checkbox">{@render control()}<span class="text">{label}</span></label>
{:else}
  {@render control()}
{/if}

<style>
  .checkbox {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: var(--icon-gap);
    min-height: 32px;
    color: var(--fg);
    cursor: pointer;
  }

  .native {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
  }

  .box {
    display: inline-grid;
    flex: none;
    place-items: center;
    width: 16px;
    height: 16px;
    border: 2px solid var(--grey-dim);
    color: var(--bg-dim);
  }

  .native:checked + .box {
    border-color: var(--purple);
    background: var(--purple);
  }

  :global(html[data-focus-ring]) .native:focus-visible + .box {
    outline: 2px solid var(--ring-color, var(--purple));
    outline-offset: 2px;
  }
</style>
