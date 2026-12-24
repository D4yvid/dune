<script lang="ts">
import Icon from './Icon.svelte';

let {
  label,
  checked = $bindable(false),
  describedby,
  onchange,
}: {
  label: string;
  checked?: boolean;
  describedby?: string;
  onchange?: (checked: boolean) => void;
} = $props();
</script>

<input
  class="native"
  type="checkbox"
  aria-label={label}
  aria-describedby={describedby}
  bind:checked
  onchange={() => onchange?.(checked)}
/>
<span class="box" aria-hidden="true">{#if checked}<Icon name="check" />{/if}</span>

<style>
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
