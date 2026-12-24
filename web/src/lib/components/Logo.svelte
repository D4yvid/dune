<script lang="ts">
import Icon from './Icon.svelte';
import { devicePixels, snapIconSize } from './pixel-grid.svelte.ts';

let {
  variant = 'color',
  size = 48,
}: {
  variant?: 'color' | 'mono';
  /** Multiples of 24 keep every pixel square. */
  size?: 24 | 48 | 72 | 96;
} = $props();

const px = $derived(snapIconSize(size, devicePixels.ratio));
</script>

{#if variant === 'color'}
  <img class="logo" src="/brand/dune.svg" alt="dune" width={px} height={px} />
{:else}
  <Icon name="dune" {size} label="dune" />
{/if}

<style>
  .logo {
    display: inline-block;
    image-rendering: pixelated;
  }
</style>
