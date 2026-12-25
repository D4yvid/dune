<script lang="ts">
import { Switch } from 'bits-ui';

let {
  label,
  checked = $bindable(false),
  onchange,
}: { label: string; checked?: boolean; onchange?: (checked: boolean) => void } = $props();
</script>

<!-- A square pixel switch: the thumb jumps a whole step, no tween. -->
<Switch.Root class="dune-toggle" aria-label={label} bind:checked onCheckedChange={(v) => onchange?.(v)}>
  <Switch.Thumb class="dune-toggle-thumb" />
</Switch.Root>

<style>
  :global(.dune-toggle) {
    display: inline-flex;
    flex: none;
    align-items: center;
    width: 36px;
    height: 20px;
    padding: 2px;
    border: 1px solid var(--bg3);
    background: var(--bg0);
    cursor: pointer;
  }

  :global(.dune-toggle[data-state='checked']) {
    border-color: var(--green);
    background: color-mix(in srgb, var(--green) 25%, var(--bg0));
  }

  :global(.dune-toggle-thumb) {
    display: block;
    width: 14px;
    height: 14px;
    background: var(--grey);
  }

  :global(.dune-toggle-thumb[data-state='checked']) {
    background: var(--green);
    transform: translateX(16px);
  }

  :global(.dune-toggle:focus-visible) {
    outline: 1px solid var(--purple);
    outline-offset: 2px;
  }
</style>
