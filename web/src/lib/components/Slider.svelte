<script lang="ts">
import { Slider } from 'bits-ui';

let {
  label,
  value = $bindable(0),
  min = 0,
  max = 100,
  step = 1,
  format = (v: number) => String(v),
  onchange,
}: {
  label: string;
  value?: number;
  min?: number;
  max?: number;
  step?: number;
  /** How the value reads beside the track. */
  format?: (value: number) => string;
  onchange?: (value: number) => void;
} = $props();
</script>

<span class="slider">
  <Slider.Root
    type="single"
    class="dune-slider"
    bind:value
    {min}
    {max}
    {step}
    aria-label={label}
    onValueCommit={(v) => onchange?.(v)}
  >
    {#snippet children({ thumbItems })}
      <span class="dune-slider-track"><Slider.Range class="dune-slider-range" /></span>
      {#each thumbItems as { index } (index)}
        <Slider.Thumb class="dune-slider-thumb" {index} aria-label={label} />
      {/each}
    {/snippet}
  </Slider.Root>
  <span class="value">{format(value)}</span>
</span>

<style>
  .slider {
    display: inline-flex;
    align-items: center;
    gap: var(--space-5);
    width: 220px;
  }

  .value {
    min-width: 6ch;
    color: var(--fg-bright);
    text-align: right;
  }

  :global(.dune-slider) {
    position: relative;
    display: flex;
    flex: 1;
    align-items: center;
    height: 20px;
    touch-action: none;
    cursor: pointer;
  }

  :global(.dune-slider-track) {
    position: relative;
    flex: 1;
    height: 4px;
    background: var(--bg3);
  }

  :global(.dune-slider-range) {
    position: absolute;
    height: 100%;
    background: var(--purple);
  }

  :global(.dune-slider-thumb) {
    display: block;
    width: 12px;
    height: 16px;
    border: 1px solid var(--bg-dim);
    background: var(--fg-bright);
  }

  :global(.dune-slider-thumb:focus-visible) {
    outline: 1px solid var(--purple);
    outline-offset: 2px;
  }
</style>
